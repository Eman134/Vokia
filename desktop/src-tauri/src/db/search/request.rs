use rusqlite::{params, Connection, Row};

use super::model::{empty_group, SearchGroup, SearchHit, SearchKind};
use crate::db::error::DbError;

const SNIPPET_TOKENS: i64 = 18;
const SNIPPET_START: &str = "<mark>";
const SNIPPET_END: &str = "</mark>";
const SNIPPET_ELLIPSIS: &str = "…";
pub(crate) const MS_PER_DAY: f64 = 86_400_000.0;
pub(crate) const RECENCY_HALF_LIFE_DAYS: f64 = 30.0;

// Os SQLs de cada tipo compartilham os mesmos parâmetros posicionais (?1..?11); aqui moram o binding e a paginação.
pub(super) struct SearchRequest<'a> {
    pub(super) conn: &'a Connection,
    pub(super) fts_query: &'a str,
    pub(super) project_id: Option<i64>,
    pub(super) limit: usize,
    pub(super) offset: usize,
    pub(super) now_ms: i64,
}

impl SearchRequest<'_> {
    fn count(&self, count_sql: &str) -> Result<usize, DbError> {
        let total =
            self.conn
                .query_row(count_sql, params![self.fts_query, self.project_id], |row| {
                    row.get::<_, i64>(0)
                })?;
        Ok(total as usize)
    }

    fn hits(
        &self,
        rows_sql: &str,
        hit_from_row: fn(&Row<'_>) -> rusqlite::Result<SearchHit>,
    ) -> Result<Vec<SearchHit>, DbError> {
        let mut stmt = self.conn.prepare_cached(rows_sql)?;
        let rows = stmt.query_map(
            params![
                self.fts_query,
                self.project_id,
                self.now_ms as f64,
                MS_PER_DAY,
                SNIPPET_START,
                SNIPPET_END,
                SNIPPET_ELLIPSIS,
                SNIPPET_TOKENS,
                RECENCY_HALF_LIFE_DAYS,
                self.limit as i64,
                self.offset as i64,
            ],
            hit_from_row,
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn next_cursor(&self, total: usize, returned: usize) -> Option<String> {
        let next = self.offset.saturating_add(returned);
        (returned >= self.limit && next < total).then(|| next.to_string())
    }

    pub(super) fn run(
        &self,
        kind: SearchKind,
        count_sql: &str,
        rows_sql: &str,
        hit_from_row: fn(&Row<'_>) -> rusqlite::Result<SearchHit>,
    ) -> Result<SearchGroup, DbError> {
        let total = self.count(count_sql)?;
        if total == 0 {
            return Ok(empty_group(kind));
        }
        let hits = self.hits(rows_sql, hit_from_row)?;
        let next_cursor = self.next_cursor(total, hits.len());
        Ok(SearchGroup {
            kind,
            total,
            hits,
            next_cursor,
        })
    }
}
