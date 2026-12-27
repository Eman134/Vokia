use rusqlite::types::Value as SqlValue;
use rusqlite::{params, Connection};

use super::super::error::DbError;
use super::rows::{decode_message_row, now_millis, RawMessageRow};

const MS_PER_DAY: f64 = 86_400_000.0;
const RECENCY_HALF_LIFE_DAYS: f64 = 30.0;
const MAX_LIKE_TERMS: usize = 8;

// Filtros comuns às duas buscas: projeto, último reset de contexto, canal, card e agente.
pub(super) struct MessageScope<'a> {
    pub(super) project_id: i64,
    pub(super) reset_after_id: Option<i64>,
    pub(super) channel_id: Option<i64>,
    pub(super) card_id: Option<&'a str>,
    pub(super) agent: Option<&'a str>,
}

// Relevância BM25 somada a um bônus de recência com meia-vida de 30 dias.
pub(super) fn search_messages_fts(
    conn: &Connection,
    fts_query: &str,
    scope: &MessageScope<'_>,
    fetch_limit: usize,
) -> Result<Vec<RawMessageRow>, DbError> {
    let mut stmt = conn.prepare_cached(
        "SELECT m.id, m.project_id, m.from_agent, m.to_agent, m.text, m.created_at, \
                m.channel_id, m.item_id, m.task_result \
         FROM search_messages_fts f \
         JOIN messages m ON m.id = f.rowid \
         WHERE search_messages_fts MATCH ?1 \
           AND m.project_id = ?2 \
           AND (?3 IS NULL OR m.id > ?3) \
           AND (?4 IS NULL OR m.channel_id = ?4) \
           AND (?5 IS NULL OR m.item_id = ?5) \
           AND (?6 IS NULL OR m.from_agent = ?6 OR m.to_agent = ?6) \
         ORDER BY ( \
             -bm25(search_messages_fts, 6.0, 2.0, 1.5, 4.0) \
             + (1.0 / (1.0 + MAX(0.0, (?7 - m.created_at) / ?8) / ?9)) \
         ) DESC, m.created_at DESC, m.id DESC \
         LIMIT ?10",
    )?;
    let rows = stmt.query_map(
        params![
            fts_query,
            scope.project_id,
            scope.reset_after_id,
            scope.channel_id,
            scope.card_id,
            scope.agent,
            now_millis() as f64,
            MS_PER_DAY,
            RECENCY_HALF_LIFE_DAYS,
            fetch_limit as i64,
        ],
        decode_message_row,
    )?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

fn escape_like_pattern(raw: &str) -> String {
    let mut escaped = String::with_capacity(raw.len() + 2);
    escaped.push('%');
    for ch in raw.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped.push('%');
    escaped
}

fn optional_text(value: Option<&str>) -> SqlValue {
    value.map_or(SqlValue::Null, |text| SqlValue::Text(text.to_string()))
}

fn optional_integer(value: Option<i64>) -> SqlValue {
    value.map_or(SqlValue::Null, SqlValue::Integer)
}

// Sem FTS: cada termo (até 8) precisa aparecer no texto ou no resultado da tarefa.
pub(super) fn search_messages_like(
    conn: &Connection,
    raw_query: &str,
    scope: &MessageScope<'_>,
    fetch_limit: usize,
) -> Result<Vec<RawMessageRow>, DbError> {
    let terms: Vec<String> =
        raw_query.split_whitespace().take(MAX_LIKE_TERMS).map(|term| escape_like_pattern(&term.to_lowercase())).collect();
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let mut sql = String::from(
        "SELECT m.id, m.project_id, m.from_agent, m.to_agent, m.text, m.created_at, \
                m.channel_id, m.item_id, m.task_result \
         FROM messages m \
         WHERE m.project_id = ?1 \
           AND (?2 IS NULL OR m.id > ?2) \
           AND (?3 IS NULL OR m.channel_id = ?3) \
           AND (?4 IS NULL OR m.item_id = ?4) \
           AND (?5 IS NULL OR m.from_agent = ?5 OR m.to_agent = ?5)",
    );
    let mut bind_values = vec![
        SqlValue::Integer(scope.project_id),
        optional_integer(scope.reset_after_id),
        optional_integer(scope.channel_id),
        optional_text(scope.card_id),
        optional_text(scope.agent),
    ];
    for term in terms {
        let idx = bind_values.len() + 1;
        sql.push_str(&format!(
            " AND (lower(m.text) LIKE ?{idx} ESCAPE '\\' OR lower(COALESCE(m.task_result, '')) LIKE ?{idx} ESCAPE '\\')"
        ));
        bind_values.push(SqlValue::Text(term));
    }
    let limit_idx = bind_values.len() + 1;
    sql.push_str(&format!(" ORDER BY m.created_at DESC, m.id DESC LIMIT ?{limit_idx}"));
    bind_values.push(SqlValue::Integer(fetch_limit as i64));

    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(bind_values), decode_message_row)?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}
