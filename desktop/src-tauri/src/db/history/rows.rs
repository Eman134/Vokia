use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection};

use crate::i18n::{self, Locale};

use super::CONTEXT_RESET_MARKER;
use super::super::error::DbError;
use super::super::messages::StoredTaskResult;

#[derive(Clone, Debug)]
pub(super) struct RawMessageRow {
    pub(super) id: i64,
    pub(super) project_id: i64,
    pub(super) from_agent: String,
    pub(super) to_agent: String,
    pub(super) text: String,
    pub(super) created_at: i64,
    pub(super) channel_id: Option<i64>,
    pub(super) item_id: Option<String>,
    pub(super) task_result: Option<String>,
}

impl RawMessageRow {
    // Mensagem só com resultado de tarefa aparece pelo objetivo da tarefa.
    pub(super) fn effective_text(&self, locale: Locale) -> String {
        if !self.text.trim().is_empty() {
            return self.text.clone();
        }
        self.task_result
            .as_deref()
            .and_then(|raw| serde_json::from_str::<StoredTaskResult>(raw).ok())
            .map(|result| result.objective.trim().to_string())
            .filter(|objective| !objective.is_empty())
            .map(|objective| i18n::format(locale, "history.taskResult", &[("objective", &objective)]))
            .unwrap_or_else(|| self.text.clone())
    }
}

pub fn is_context_reset_marker(text: &str) -> bool {
    let Some(first_line) = text.lines().map(str::trim).find(|line| !line.is_empty()) else {
        return false;
    };
    let lower = first_line.to_ascii_lowercase();
    lower.starts_with(CONTEXT_RESET_MARKER)
        || lower.starts_with("[reset de contexto]")
        || lower.starts_with("[session reset]")
        || lower.starts_with("--- context reset ---")
        || lower == "/reset"
        || lower == "/clear"
}

pub(super) fn ensure_project_exists(conn: &Connection, project_id: i64) -> Result<(), DbError> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
        [project_id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(DbError::ProjectNotFound(project_id));
    }
    Ok(())
}

pub(super) fn table_exists(conn: &Connection, table: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        [table],
        |row| row.get(0),
    )
}

pub(super) fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub(super) fn normalize_opt(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|text| !text.is_empty())
}

pub(super) fn decode_message_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawMessageRow> {
    Ok(RawMessageRow {
        id: row.get(0)?,
        project_id: row.get(1)?,
        from_agent: row.get(2)?,
        to_agent: row.get(3)?,
        text: row.get(4)?,
        created_at: row.get(5)?,
        channel_id: row.get(6)?,
        item_id: row.get(7)?,
        task_result: row.get(8)?,
    })
}

pub(super) fn find_last_reset_marker_id(
    conn: &Connection,
    project_id: i64,
    channel_id: Option<i64>,
    card_id: Option<&str>,
    agent: Option<&str>,
) -> Result<Option<i64>, DbError> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, text FROM messages \
         WHERE project_id = ?1 \
           AND ((?2 IS NULL AND COALESCE(channel_id, 0) = 0) OR (?2 IS NOT NULL AND (channel_id IS NULL OR channel_id = ?2))) \
           AND ((?3 IS NULL AND item_id IS NULL) OR (?3 IS NOT NULL AND (item_id IS NULL OR item_id = ?3))) \
           AND (?4 IS NULL OR from_agent = ?4 OR to_agent = ?4 OR from_agent = 'system') \
           AND ( \
               lower(trim(text)) LIKE '[context reset]%' \
               OR lower(trim(text)) LIKE '[reset de contexto]%' \
               OR lower(trim(text)) LIKE '[session reset]%' \
               OR lower(trim(text)) LIKE '--- context reset ---%' \
               OR lower(trim(text)) = '/reset' \
               OR lower(trim(text)) = '/clear' \
           ) \
         ORDER BY id DESC \
         LIMIT 20",
    )?;
    let rows = stmt.query_map(params![project_id, channel_id, card_id, agent], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (id, text) = row?;
        if is_context_reset_marker(&text) {
            return Ok(Some(id));
        }
    }
    Ok(None)
}
