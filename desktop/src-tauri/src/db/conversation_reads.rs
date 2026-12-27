use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use super::backlog::DONE_COLUMN;
use super::connection::Db;
use super::ephemeral::room_concluded_sql;
use super::error::DbError;
use super::messages::GENERAL_CHANNEL_ID;
use crate::events::Speaker;

const NOW_MS_SQL: &str = "CAST(unixepoch('subsec') * 1000 AS INTEGER)";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ConversationKind {
    Channel,
    Thread,
    Room,
}

impl ConversationKind {
    fn as_str(self) -> &'static str {
        match self {
            ConversationKind::Channel => "channel",
            ConversationKind::Thread => "thread",
            ConversationKind::Room => "room",
        }
    }

    fn parse(value: &str) -> Self {
        match value {
            "thread" => ConversationKind::Thread,
            "room" => ConversationKind::Room,
            _ => ConversationKind::Channel,
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UnreadConversation {
    pub project_id: Option<i64>,
    pub kind: ConversationKind,
    pub reference: String,
    pub count: i64,
    pub last_message_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel_name: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecentChannel {
    pub project_id: i64,
    pub channel_id: i64,
    pub name: Option<String>,
    pub last_message_at: i64,
}

// Só avança: uma marca antiga nunca desfaz a leitura.
pub(super) fn record_read(
    conn: &Connection,
    project_id: Option<i64>,
    kind: ConversationKind,
    reference: &str,
    read_until: Option<i64>,
) -> rusqlite::Result<()> {
    conn.execute(
        &format!(
            "INSERT INTO conversation_reads(project_id, kind, reference, last_read_at) \
             VALUES (?1, ?2, ?3, COALESCE(?4, {NOW_MS_SQL})) \
             ON CONFLICT(kind, COALESCE(project_id, 0), reference) \
             DO UPDATE SET last_read_at = MAX(last_read_at, excluded.last_read_at)"
        ),
        params![project_id, kind.as_str(), reference, read_until],
    )?;
    Ok(())
}

impl Db {
    // Canais com conversa em todos os projetos, lidos ou não. O #geral (id 0) não tem registro nem nome; arquivado fica de fora.
    pub fn list_recent_channels(&self) -> Result<Vec<RecentChannel>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT message.project_id, COALESCE(message.channel_id, {GENERAL_CHANNEL_ID}), MAX(channel.name), MAX(message.created_at) \
             FROM messages message \
             LEFT JOIN channels channel ON channel.id = message.channel_id AND channel.project_id = message.project_id \
             WHERE NULLIF(message.item_id, '') IS NULL \
               AND (COALESCE(message.channel_id, {GENERAL_CHANNEL_ID}) = {GENERAL_CHANNEL_ID} \
                    OR (channel.id IS NOT NULL AND channel.archived_at IS NULL)) \
             GROUP BY message.project_id, COALESCE(message.channel_id, {GENERAL_CHANNEL_ID}) \
             ORDER BY MAX(message.created_at) DESC"
        ))?;
        let rows = statement.query_map([], |row| {
            Ok(RecentChannel {
                project_id: row.get(0)?,
                channel_id: row.get(1)?,
                name: row.get(2)?,
                last_message_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // `reference` é o id do canal (0 = #geral), do card ou da conversa sem card. Conversa sem registro está toda não lida.
    // Mensagem de canal excluído está excluída; canal arquivado e thread concluída estão guardados e não pedem atenção.
    pub fn list_unread(&self, project_id: Option<i64>) -> Result<Vec<UnreadConversation>, DbError> {
        let conn = self.read_conn()?;
        let concluded_room = room_concluded_sql("incoming.reference");
        let mut statement = conn.prepare_cached(&format!(
            "WITH incoming(project_id, kind, reference, created_at, channel_name) AS ( \
                 SELECT message.project_id, \
                        CASE WHEN NULLIF(message.item_id, '') IS NULL THEN 'channel' ELSE 'thread' END, \
                        COALESCE(NULLIF(message.item_id, ''), CAST(COALESCE(message.channel_id, {GENERAL_CHANNEL_ID}) AS TEXT)), \
                        message.created_at, \
                        CASE WHEN NULLIF(message.item_id, '') IS NULL THEN channel.name ELSE NULL END \
                 FROM messages message \
                 LEFT JOIN channels channel ON channel.id = message.channel_id AND channel.project_id = message.project_id \
                 WHERE message.from_agent <> ?2 \
                   AND (NULLIF(message.item_id, '') IS NOT NULL \
                        OR COALESCE(message.channel_id, {GENERAL_CHANNEL_ID}) = {GENERAL_CHANNEL_ID} \
                        OR (channel.id IS NOT NULL AND channel.archived_at IS NULL)) \
                 UNION ALL \
                 SELECT room.project_id, 'room', message.room_id, message.created_at, NULL \
                 FROM ephemeral_messages message JOIN ephemeral_rooms room ON room.id = message.room_id \
                 WHERE message.from_agent <> ?2 \
             ) \
             SELECT incoming.project_id, incoming.kind, incoming.reference, COUNT(*), MAX(incoming.created_at), MAX(incoming.channel_name) \
             FROM incoming \
             LEFT JOIN conversation_reads seen ON seen.kind = incoming.kind AND seen.reference = incoming.reference \
                  AND COALESCE(seen.project_id, 0) = CASE WHEN incoming.kind = 'room' THEN 0 ELSE incoming.project_id END \
             WHERE (?1 IS NULL OR incoming.project_id = ?1) \
               AND incoming.created_at > COALESCE(seen.last_read_at, 0) \
               AND NOT (incoming.kind = 'thread' AND EXISTS(SELECT 1 FROM backlog_items card \
                    WHERE card.project_id = incoming.project_id AND card.id = incoming.reference AND card.\"column\" = ?3)) \
               AND NOT (incoming.kind = 'room' AND {concluded_room}) \
             GROUP BY incoming.project_id, incoming.kind, incoming.reference \
             ORDER BY MAX(incoming.created_at) DESC"
        ))?;
        let rows = statement.query_map(params![project_id, Speaker::User.as_str(), DONE_COLUMN], |row| {
            Ok(UnreadConversation {
                project_id: row.get(0)?,
                kind: ConversationKind::parse(&row.get::<_, String>(1)?),
                reference: row.get(2)?,
                count: row.get(3)?,
                last_message_at: row.get(4)?,
                channel_name: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // A conversa sem card é identificada só pelo id: ela pode trocar de projeto sem perder a leitura.
    pub fn mark_conversation_read(
        &self,
        project_id: Option<i64>,
        kind: ConversationKind,
        reference: &str,
        read_until: Option<i64>,
    ) -> Result<(), DbError> {
        let project_id = project_id.filter(|_| kind != ConversationKind::Room);
        record_read(&*self.conn()?, project_id, kind, reference, read_until)?;
        Ok(())
    }
}
