use rusqlite::Row;

use super::model::{non_empty, SearchGroup, SearchHit, SearchKind};
use super::request::SearchRequest;
use crate::db::error::DbError;

const COUNT_SQL: &str = "SELECT COUNT(*) \
         FROM search_projects_fts f \
         JOIN projects p ON p.id = f.rowid \
         WHERE search_projects_fts MATCH ?1 \
           AND (?2 IS NULL OR p.id = ?2)";

const ROWS_SQL: &str = "SELECT p.id, p.name, p.path, p.description, \
                COALESCE((SELECT MAX(m.created_at) FROM messages m WHERE m.project_id = p.id), p.created_at) AS ts, \
                snippet(search_projects_fts, -1, ?5, ?6, ?7, ?8) AS snip, \
                (-bm25(search_projects_fts, 10.0, 5.0, 3.0, 4.0) \
                 + (1.0 / (1.0 + MAX(0.0, (?3 - COALESCE((SELECT MAX(m.created_at) FROM messages m WHERE m.project_id = p.id), p.created_at)) / ?4) / ?9))) AS rank_score \
         FROM search_projects_fts f \
         JOIN projects p ON p.id = f.rowid \
         WHERE search_projects_fts MATCH ?1 \
           AND (?2 IS NULL OR p.id = ?2) \
         ORDER BY rank_score DESC, ts DESC, p.id DESC \
         LIMIT ?10 OFFSET ?11";

fn hit_from_row(row: &Row<'_>) -> rusqlite::Result<SearchHit> {
    let pid: i64 = row.get(0)?;
    let name: String = row.get(1)?;
    let path: String = row.get(2)?;
    let description: String = row.get(3)?;
    let ts: i64 = row.get(4)?;
    let snippet: Option<String> = row.get(5)?;
    let score: f64 = row.get(6)?;
    let subtitle = if description.trim().is_empty() {
        Some(path)
    } else {
        Some(description)
    };
    Ok(SearchHit {
        kind: SearchKind::Projects,
        id: pid.to_string(),
        title: name.clone(),
        subtitle,
        snippet: non_empty(snippet),
        project_id: Some(pid),
        project_name: Some(name),
        item_id: None,
        channel_id: None,
        from_agent: None,
        to_agent: None,
        artifact_kind: None,
        column: None,
        timestamp: Some(ts),
        score,
    })
}

pub(super) fn search(request: &SearchRequest<'_>) -> Result<SearchGroup, DbError> {
    request.run(SearchKind::Projects, COUNT_SQL, ROWS_SQL, hit_from_row)
}
