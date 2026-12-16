use rusqlite::Row;

use super::model::{non_empty, SearchGroup, SearchHit, SearchKind};
use super::request::SearchRequest;
use crate::db::error::DbError;

const COUNT_SQL: &str = "SELECT COUNT(*) \
         FROM search_artifacts_fts f \
         JOIN artifact_documents d ON d.rowid = f.rowid \
         WHERE search_artifacts_fts MATCH ?1 \
           AND (?2 IS NULL OR d.project_id = ?2)";

const ROWS_SQL: &str =
    "SELECT d.project_id, p.name, d.id, d.kind, d.title, d.summary, d.author, d.updated_at, \
                snippet(search_artifacts_fts, -1, ?5, ?6, ?7, ?8) AS snip, \
                (-bm25(search_artifacts_fts, 8.0, 5.0, 2.0, 4.0) \
                 + (1.0 / (1.0 + MAX(0.0, (?3 - d.updated_at) / ?4) / ?9))) AS rank_score \
         FROM search_artifacts_fts f \
         JOIN artifact_documents d ON d.rowid = f.rowid \
         JOIN projects p ON p.id = d.project_id \
         WHERE search_artifacts_fts MATCH ?1 \
           AND (?2 IS NULL OR d.project_id = ?2) \
         ORDER BY rank_score DESC, d.updated_at DESC, d.rowid DESC \
         LIMIT ?10 OFFSET ?11";

fn hit_from_row(row: &Row<'_>) -> rusqlite::Result<SearchHit> {
    let pid: i64 = row.get(0)?;
    let project_name: String = row.get(1)?;
    let id: String = row.get(2)?;
    let doc_kind: String = row.get(3)?;
    let title: String = row.get(4)?;
    let summary: String = row.get(5)?;
    let author: Option<String> = row.get(6)?;
    let updated_at: i64 = row.get(7)?;
    let snippet: Option<String> = row.get(8)?;
    let score: f64 = row.get(9)?;
    Ok(SearchHit {
        kind: SearchKind::Artifacts,
        id,
        title,
        subtitle: non_empty(Some(summary)),
        snippet: non_empty(snippet),
        project_id: Some(pid),
        project_name: Some(project_name),
        item_id: None,
        channel_id: None,
        from_agent: author,
        to_agent: None,
        artifact_kind: Some(doc_kind),
        column: None,
        timestamp: Some(updated_at),
        score,
    })
}

pub(super) fn search(request: &SearchRequest<'_>) -> Result<SearchGroup, DbError> {
    request.run(SearchKind::Artifacts, COUNT_SQL, ROWS_SQL, hit_from_row)
}
