use rusqlite::Row;

use super::model::{compact_title, non_empty, SearchGroup, SearchHit, SearchKind};
use super::request::SearchRequest;
use crate::db::error::DbError;

const COUNT_SQL: &str = "SELECT COUNT(*) \
         FROM search_memories_fts f \
         JOIN project_memories m ON m.rowid = f.rowid \
         WHERE search_memories_fts MATCH ?1 \
           AND (?2 IS NULL OR m.project_id = ?2)";

const ROWS_SQL: &str = "SELECT m.id, m.project_id, p.name, m.fact, m.source, m.updated_at, \
                snippet(search_memories_fts, -1, ?5, ?6, ?7, ?8) AS snip, \
                (-bm25(search_memories_fts, 8.0, 3.0) \
                 + (1.0 / (1.0 + MAX(0.0, (?3 - m.updated_at) / ?4) / ?9))) AS rank_score \
         FROM search_memories_fts f \
         JOIN project_memories m ON m.rowid = f.rowid \
         JOIN projects p ON p.id = m.project_id \
         WHERE search_memories_fts MATCH ?1 \
           AND (?2 IS NULL OR m.project_id = ?2) \
         ORDER BY rank_score DESC, m.updated_at DESC, m.rowid DESC \
         LIMIT ?10 OFFSET ?11";

fn hit_from_row(row: &Row<'_>) -> rusqlite::Result<SearchHit> {
    let id: String = row.get(0)?;
    let pid: i64 = row.get(1)?;
    let project_name: String = row.get(2)?;
    let fact: String = row.get(3)?;
    let source: Option<String> = row.get(4)?;
    let updated_at: Option<i64> = row.get(5)?;
    let snippet: Option<String> = row.get(6)?;
    let score: f64 = row.get(7)?;
    Ok(SearchHit {
        kind: SearchKind::Memories,
        id,
        title: compact_title(&fact, 120),
        subtitle: non_empty(source),
        snippet: non_empty(snippet),
        project_id: Some(pid),
        project_name: Some(project_name),
        item_id: None,
        channel_id: None,
        from_agent: None,
        to_agent: None,
        artifact_kind: None,
        column: None,
        timestamp: updated_at,
        score,
    })
}

pub(super) fn search(request: &SearchRequest<'_>) -> Result<SearchGroup, DbError> {
    request.run(SearchKind::Memories, COUNT_SQL, ROWS_SQL, hit_from_row)
}
