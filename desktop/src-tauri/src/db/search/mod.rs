mod artifacts;
mod cards;
mod memories;
mod messages;
mod model;
mod plans;
mod projects;
mod query;
mod request;

use std::time::{SystemTime, UNIX_EPOCH};

use super::connection::Db;
use super::error::DbError;
use model::empty_group;
use request::SearchRequest;

pub use model::{GlobalSearchQuery, GlobalSearchResponse, SearchGroup, SearchHit, SearchKind};
pub(crate) use query::fts_prefix_terms;
pub use query::{build_fts_query, resolve_limit};
pub(crate) use request::{MS_PER_DAY, RECENCY_HALF_LIFE_DAYS};

#[cfg(test)]
#[path = "../../../tests/search_tests.rs"]
mod tests;

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl Db {
    pub fn global_search(
        &self,
        query: &GlobalSearchQuery,
    ) -> Result<GlobalSearchResponse, DbError> {
        let conn = self.read_conn()?;
        let kinds = query::resolve_kinds(query.kinds.as_deref());
        let fts_query = build_fts_query(&query.query);
        let now_ms = now_millis();

        let mut groups = Vec::with_capacity(kinds.len());
        let mut total = 0usize;
        for kind in kinds {
            let group = match fts_query.as_deref() {
                None => empty_group(kind),
                Some(fts_query) => {
                    let request = SearchRequest {
                        conn: &conn,
                        fts_query,
                        project_id: query.project_id,
                        limit: query::resolve_limit(query.limit),
                        offset: query.offset,
                        now_ms,
                    };
                    search_kind(&request, kind)?
                }
            };
            total += group.total;
            groups.push(group);
        }
        Ok(GlobalSearchResponse {
            query: query.query.trim().to_string(),
            total,
            groups,
        })
    }
}

fn search_kind(request: &SearchRequest<'_>, kind: SearchKind) -> Result<SearchGroup, DbError> {
    match kind {
        SearchKind::Agents => Ok(empty_group(kind)),
        SearchKind::Projects => projects::search(request),
        SearchKind::Cards => cards::search(request),
        SearchKind::Plans => plans::search(request),
        SearchKind::Artifacts => artifacts::search(request),
        SearchKind::Memories => memories::search(request),
        SearchKind::Messages => messages::search(request),
    }
}
