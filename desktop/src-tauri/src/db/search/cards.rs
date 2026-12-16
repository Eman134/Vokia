use rusqlite::Row;

use super::model::{non_empty, SearchGroup, SearchHit, SearchKind};
use super::request::SearchRequest;
use crate::db::error::DbError;

const COUNT_SQL: &str = "SELECT COUNT(*) \
         FROM search_cards_fts f \
         JOIN backlog_items b ON b.rowid = f.rowid \
         WHERE search_cards_fts MATCH ?1 \
           AND b.archived_at IS NULL \
           AND (?2 IS NULL OR b.project_id = ?2)";

const ROWS_SQL: &str = "SELECT b.project_id, p.name, b.id, b.title, b.\"column\", b.who, \
                COALESCE(b.cycle_started_at, p.created_at) AS ts, \
                snippet(search_cards_fts, -1, ?5, ?6, ?7, ?8) AS snip, \
                (-bm25(search_cards_fts, 10.0, 8.0, 2.5, 5.0) \
                 + (1.0 / (1.0 + MAX(0.0, (?3 - COALESCE(b.cycle_started_at, p.created_at)) / ?4) / ?9))) AS rank_score \
         FROM search_cards_fts f \
         JOIN backlog_items b ON b.rowid = f.rowid \
         JOIN projects p ON p.id = b.project_id \
         WHERE search_cards_fts MATCH ?1 \
           AND b.archived_at IS NULL \
           AND (?2 IS NULL OR b.project_id = ?2) \
         ORDER BY rank_score DESC, b.position DESC, b.rowid DESC \
         LIMIT ?10 OFFSET ?11";

fn hit_from_row(row: &Row<'_>) -> rusqlite::Result<SearchHit> {
    let pid: i64 = row.get(0)?;
    let project_name: String = row.get(1)?;
    let id: String = row.get(2)?;
    let title: String = row.get(3)?;
    let column: String = row.get(4)?;
    let who: String = row.get(5)?;
    let ts: Option<i64> = row.get(6)?;
    let snippet: Option<String> = row.get(7)?;
    let score: f64 = row.get(8)?;
    let subtitle = Some(format!("{id} · {column}"));
    Ok(SearchHit {
        kind: SearchKind::Cards,
        id: id.clone(),
        title,
        subtitle,
        snippet: non_empty(snippet),
        project_id: Some(pid),
        project_name: Some(project_name),
        item_id: Some(id),
        channel_id: None,
        from_agent: Some(who),
        to_agent: None,
        artifact_kind: None,
        column: Some(column),
        timestamp: ts,
        score,
    })
}

pub(super) fn search(request: &SearchRequest<'_>) -> Result<SearchGroup, DbError> {
    request.run(SearchKind::Cards, COUNT_SQL, ROWS_SQL, hit_from_row)
}
