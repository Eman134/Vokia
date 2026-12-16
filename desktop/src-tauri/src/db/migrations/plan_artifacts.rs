use rusqlite::Transaction;

use crate::plan_proposal::parse_proposal;

use super::columns::ensure_column;
use super::super::artifacts::replace_artifact;
use super::super::backlog::refresh_children;
use super::table_schemas::ARTIFACT_DOCUMENTS_SCHEMA;

// Planos antigos viram artefato, mas não ganham etapas: o item pode já ter sido executado (P3).
pub(super) const PLANS_WITHOUT_ARTIFACT_SQL: &str = "SELECT saved.project_id, saved.item_id, saved.text, saved.agent, card.title \
    FROM item_plans AS saved \
    JOIN backlog_items AS card ON card.project_id = saved.project_id AND card.id = saved.item_id \
    WHERE trim(COALESCE(saved.text, '')) <> '' AND NOT EXISTS (SELECT 1 FROM artifacts AS artifact \
        WHERE artifact.project_id = saved.project_id AND artifact.item_id = saved.item_id)";

// CASE em cascata: json_type falha em JSON inválido, e só a primeira condição verdadeira é avaliada.
pub(super) const VALID_TASKS: &str = "CASE WHEN NOT json_valid(item.tasks) THEN '[]' \
    WHEN json_type(item.tasks) = 'array' THEN item.tasks ELSE '[]' END";

pub(super) const MICRO_TASK_PARENTS_SQL: &str = "SELECT item.project_id, item.id FROM backlog_items AS item \
    WHERE json_array_length({tasks}) > 0";

pub(super) const MICRO_TASK_CARDS_SQL: &str = "INSERT INTO backlog_items (project_id, id, title, \"type\", state, \
        parent, description, who, \"by\", is_new, \"column\", origin, position) \
    SELECT item.project_id, \
        'micro-' || item.id || '.' || (task.key + 1), \
        json_extract(task.value, '$.title'), \
        item.\"type\", 'vazio', item.id, \
        NULLIF(trim(COALESCE(json_extract(task.value, '$.script.context'), '')), ''), \
        COALESCE(json_extract(task.value, '$.who'), item.who), \
        COALESCE(json_extract(task.value, '$.who'), item.who), \
        0, \
        CASE json_extract(task.value, '$.status') \
            WHEN 'ready' THEN 'Ready' WHEN 'em andamento' THEN 'In progress' \
            WHEN 'em revisão' THEN 'In review' WHEN 'feito' THEN 'Done' ELSE 'Backlog' END, \
        'agente', \
        (SELECT COALESCE(MAX(last.position), 0) FROM backlog_items AS last WHERE last.project_id = item.project_id) \
            + ROW_NUMBER() OVER (PARTITION BY item.project_id ORDER BY item.position, task.key) \
    FROM backlog_items AS item, json_each({tasks}) AS task \
    WHERE trim(COALESCE(json_extract(task.value, '$.title'), '')) <> '' \
    ON CONFLICT(project_id, id) DO NOTHING";

pub(super) const CLEAR_MICRO_TASKS_SQL: &str = "UPDATE backlog_items AS item SET tasks = '[]' \
    WHERE json_array_length({tasks}) > 0";

pub(super) fn migrate_plan_artifacts(tx: &Transaction) -> rusqlite::Result<()> {
    let pending = {
        let mut statement = tx.prepare(PLANS_WITHOUT_ARTIFACT_SQL)?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    for (project_id, item_id, text, agent, title) in pending {
        let draft = parse_proposal(&text);
        replace_artifact(tx, project_id, &item_id, &title, &text, agent.as_deref(), &draft)?;
    }
    Ok(())
}

// Micro-tarefa vira card filho do item (D10); id derivado e lista esvaziada tornam a migração repetível.
pub(super) fn migrate_micro_tasks(tx: &Transaction) -> rusqlite::Result<()> {
    let parents = {
        let mut statement = tx.prepare(&MICRO_TASK_PARENTS_SQL.replace("{tasks}", VALID_TASKS))?;
        let rows = statement.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    tx.execute_batch(&MICRO_TASK_CARDS_SQL.replace("{tasks}", VALID_TASKS))?;
    tx.execute_batch(&CLEAR_MICRO_TASKS_SQL.replace("{tasks}", VALID_TASKS))?;
    for (project_id, item_id) in parents {
        refresh_children(tx, project_id, &item_id)?;
    }
    Ok(())
}

pub(super) fn migrate_artifact_documents(tx: &Transaction) -> rusqlite::Result<()> {
    let sql: String = tx.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'artifact_documents'",
        [],
        |row| row.get(0),
    )?;
    if !sql.contains("'arquivo'") {
        tx.execute_batch("ALTER TABLE artifact_documents RENAME TO artifact_documents_legacy;")?;
        tx.execute_batch(ARTIFACT_DOCUMENTS_SCHEMA)?;
        tx.execute_batch(
            "INSERT INTO artifact_documents
             (project_id, id, kind, seq, title, summary, body, tags, author, created_at, updated_at)
             SELECT project_id, id, kind, seq, title, summary, body, tags, author, created_at, updated_at
             FROM artifact_documents_legacy;
             DROP TABLE artifact_documents_legacy;
             DROP TABLE IF EXISTS search_artifacts_fts;",
        )?;
    }
    ensure_column(tx, "artifact_documents", "file_path", "TEXT")
}
