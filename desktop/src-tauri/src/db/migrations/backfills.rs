use super::columns::ensure_column;
use super::table_schemas::PERMISSION_SCHEMA;
use rusqlite::{Connection, Transaction};

use super::super::backlog::{parse_activity_timestamp_ms, Activity};

// Antes de o fluxo gravar o canal em toda mensagem, a tela deduzia o canal de uma mensagem entre agentes pelos membros
// (o menor canal que tem os dois; empate, o de menor id). A dedução vira dado uma única vez, junto com a coluna item_id.
pub(super) fn backfill_agent_message_channels(tx: &Transaction) -> rusqlite::Result<()> {
    let mut channels: Vec<(i64, i64, Vec<String>)> = Vec::new();
    {
        let mut statement = tx.prepare("SELECT id, project_id, members FROM channels ORDER BY id")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?))
        })?;
        for row in rows {
            let (id, project_id, members) = row?;
            if let Ok(members) = serde_json::from_str::<Vec<String>>(&members) {
                channels.push((id, project_id, members));
            }
        }
    }
    if channels.is_empty() {
        return Ok(());
    }
    let mut updates: Vec<(i64, i64)> = Vec::new();
    {
        let mut statement = tx.prepare(
            "SELECT id, project_id, from_agent, to_agent FROM messages \
             WHERE channel_id IS NULL AND from_agent <> 'user' AND to_agent <> 'user'",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (message_id, project_id, from, to) = row?;
            let best = channels
                .iter()
                .filter(|(_, channel_project, members)| {
                    *channel_project == project_id && members.contains(&from) && members.contains(&to)
                })
                .min_by_key(|(id, _, members)| (members.len(), *id));
            if let Some((channel_id, _, _)) = best {
                updates.push((message_id, *channel_id));
            }
        }
    }
    for (message_id, channel_id) in updates {
        tx.execute("UPDATE messages SET channel_id = ?1 WHERE id = ?2", [channel_id, message_id])?;
    }
    Ok(())
}

// Preenche closed_at apenas para cards já em Done sem data; mantém NULL se não houver histórico.
pub(super) fn backfill_done_closed_at(tx: &Transaction) -> rusqlite::Result<()> {
    let mut stmt = tx.prepare(
        "SELECT project_id, id, activity, cycle_started_at FROM backlog_items \
         WHERE \"column\" = 'Done' AND closed_at IS NULL",
    )?;
    let rows: Vec<(i64, String, String, Option<i64>)> = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);

    for (project_id, id, activity_raw, cycle_started_at) in rows {
        let activity_ts = serde_json::from_str::<Vec<Activity>>(&activity_raw)
            .ok()
            .and_then(|entries| {
                entries
                    .iter()
                    .filter_map(|entry| parse_activity_timestamp_ms(&entry.at))
                    .max()
            });
        if let Some(closed_at) = activity_ts.or(cycle_started_at) {
            tx.execute(
                "UPDATE backlog_items SET closed_at = ?3 \
                 WHERE project_id = ?1 AND id = ?2 AND closed_at IS NULL",
                rusqlite::params![project_id, id, closed_at],
            )?;
        }
    }
    Ok(())
}

// Recovery de startup: execuções que estavam em andamento quando o app fechou passam a 'interrompido'.
// Roda a cada abertura do banco, independente de `schema_version`.
pub(in crate::db) fn recover_interrupted_runs(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE orch_runs SET state = 'interrompido' WHERE state = 'em_andamento'",
        [],
    )?;
    conn.execute(
        "UPDATE ephemeral_runs SET state = 'interrompido' WHERE state = 'em_andamento'",
        [],
    )?;
    Ok(())
}

// Fim das conversas individuais: apaga as mensagens dos chats diretos (com o usuário, sem canal nem card).
pub(super) fn migrate_v48_drop_direct_chats(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "DELETE FROM messages
           WHERE channel_id IS NULL AND item_id IS NULL AND (from_agent = 'user' OR to_agent = 'user');",
    )
}

pub(super) fn migrate_v49_scope_permission_results(tx: &Transaction) -> rusqlite::Result<()> {
    // Bancos que já tinham passado da migração quando a tabela ou a coluna entrou nela nunca as criaram.
    tx.execute_batch(PERMISSION_SCHEMA)?;
    ensure_column(tx, "memory_edges", "confidence", "REAL NOT NULL DEFAULT 0.5")?;
    let scoped: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM pragma_table_info('permission_results') WHERE name = 'channel_id')",
        [],
        |row| row.get(0),
    )?;
    if scoped {
        return Ok(());
    }
    tx.execute_batch(
        "ALTER TABLE permission_results ADD COLUMN channel_id INTEGER;
         ALTER TABLE permission_results ADD COLUMN item_id TEXT;",
    )
}

// O que já existia na atualização entra como lido; sem isso todas as conversas antigas apareceriam como novidade.
pub(super) fn migrate_v50_conversation_reads(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS conversation_reads (
            project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
            kind TEXT NOT NULL CHECK (kind IN ('channel','thread','room')),
            reference TEXT NOT NULL,
            last_read_at INTEGER NOT NULL
        );
        CREATE UNIQUE INDEX IF NOT EXISTS conversation_reads_key
            ON conversation_reads(kind, COALESCE(project_id, 0), reference);
        CREATE TRIGGER IF NOT EXISTS conversation_reads_room_deleted AFTER DELETE ON ephemeral_rooms BEGIN
            DELETE FROM conversation_reads WHERE kind = 'room' AND reference = OLD.id;
        END;
        INSERT OR IGNORE INTO conversation_reads(project_id, kind, reference, last_read_at)
            SELECT project_id, 'channel', CAST(COALESCE(channel_id, 0) AS TEXT), MAX(created_at)
            FROM messages WHERE NULLIF(item_id, '') IS NULL GROUP BY project_id, COALESCE(channel_id, 0);
        INSERT OR IGNORE INTO conversation_reads(project_id, kind, reference, last_read_at)
            SELECT project_id, 'thread', item_id, MAX(created_at)
            FROM messages WHERE NULLIF(item_id, '') IS NOT NULL GROUP BY project_id, item_id;
        INSERT OR IGNORE INTO conversation_reads(project_id, kind, reference, last_read_at)
            SELECT NULL, 'room', room_id, MAX(created_at) FROM ephemeral_messages GROUP BY room_id;",
    )
}

// Excluir canal passou a apagar as mensagens dele; isto apaga o que as exclusões anteriores deixaram.
pub(super) fn migrate_v51_purge_deleted_channels(tx: &Transaction) -> rusqlite::Result<()> {
    for (table, extra) in [("messages", ""), ("permission_results", ""), ("decisions", "AND resolved_at IS NOT NULL")] {
        tx.execute(
            &format!(
                "DELETE FROM {table} WHERE channel_id <> 0 AND NULLIF(item_id, '') IS NULL {extra} \
                 AND NOT EXISTS (SELECT 1 FROM channels c WHERE c.id = {table}.channel_id AND c.project_id = {table}.project_id)"
            ),
            [],
        )?;
    }
    Ok(())
}

// Índices de cobertura para eliminar varreduras completas em list_backlog, list_unread e work_hub.
pub(super) fn migrate_v52_performance_indexes(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS orch_handoffs_by_item \
             ON orch_handoffs(project_id, item_id) WHERE item_id IS NOT NULL; \
         CREATE INDEX IF NOT EXISTS messages_unread_idx \
             ON messages(project_id, item_id, channel_id, created_at); \
         CREATE INDEX IF NOT EXISTS backlog_items_top_level \
             ON backlog_items(project_id, \"column\") WHERE parent IS NULL;",
    )
}
