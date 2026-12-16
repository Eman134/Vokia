use rusqlite::Row;

use super::model::{compact_title, non_empty, SearchGroup, SearchHit, SearchKind};
use super::request::SearchRequest;
use crate::db::error::DbError;

const COUNT_SQL: &str = "SELECT COUNT(*) \
         FROM search_messages_fts f \
         JOIN messages m ON m.id = f.rowid \
         WHERE search_messages_fts MATCH ?1 \
           AND (?2 IS NULL OR m.project_id = ?2)";

const ROWS_SQL: &str =
    "SELECT m.id, m.project_id, p.name, m.from_agent, m.to_agent, m.text, m.created_at, \
                m.channel_id, m.item_id, \
                snippet(search_messages_fts, -1, ?5, ?6, ?7, ?8) AS snip, \
                (-bm25(search_messages_fts, 6.0, 2.0, 1.5, 4.0) \
                 + (1.0 / (1.0 + MAX(0.0, (?3 - m.created_at) / ?4) / ?9))) AS rank_score \
         FROM search_messages_fts f \
         JOIN messages m ON m.id = f.rowid \
         JOIN projects p ON p.id = m.project_id \
         WHERE search_messages_fts MATCH ?1 \
           AND (?2 IS NULL OR m.project_id = ?2) \
         ORDER BY rank_score DESC, m.created_at DESC, m.id DESC \
         LIMIT ?10 OFFSET ?11";

fn hit_from_row(row: &Row<'_>) -> rusqlite::Result<SearchHit> {
    let id: i64 = row.get(0)?;
    let pid: i64 = row.get(1)?;
    let project_name: String = row.get(2)?;
    let from_agent: String = row.get(3)?;
    let to_agent: String = row.get(4)?;
    let text: String = row.get(5)?;
    let created_at: i64 = row.get(6)?;
    let channel_id: Option<i64> = row.get(7)?;
    let item_id: Option<String> = row.get(8)?;
    let snippet: Option<String> = row.get(9)?;
    let score: f64 = row.get(10)?;
    let title = compact_title(&text, 96);
    let title = if title.is_empty() {
        format!("{from_agent} → {to_agent}")
    } else {
        title
    };
    let subtitle = item_id
        .as_ref()
        .map(|card| format!("{from_agent} → {to_agent} · {card}"))
        .or_else(|| Some(format!("{from_agent} → {to_agent}")));
    Ok(SearchHit {
        kind: SearchKind::Messages,
        id: id.to_string(),
        title,
        subtitle,
        snippet: non_empty(snippet),
        project_id: Some(pid),
        project_name: Some(project_name),
        item_id,
        channel_id,
        from_agent: Some(from_agent),
        to_agent: Some(to_agent),
        artifact_kind: None,
        column: None,
        timestamp: Some(created_at),
        score,
    })
}

pub(super) fn search(request: &SearchRequest<'_>) -> Result<SearchGroup, DbError> {
    request.run(SearchKind::Messages, COUNT_SQL, ROWS_SQL, hit_from_row)
}
