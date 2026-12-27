use rusqlite::Connection;

use crate::i18n::Locale;

use super::super::connection::Db;
use super::super::error::DbError;
use super::super::search::build_fts_query;
use super::excerpt::{build_excerpt, serialized_char_len};
use super::message_search::{search_messages_fts, search_messages_like, MessageScope};
use super::model::{HistorySearchHit, HistorySearchQuery, HistorySearchResponse};
use super::rows::{
    ensure_project_exists, find_last_reset_marker_id, is_context_reset_marker, normalize_opt, table_exists,
    RawMessageRow,
};
use super::{
    HISTORY_SEARCH_DEFAULT_LIMIT, HISTORY_SEARCH_EXCERPT_MAX_CHARS, HISTORY_SEARCH_MAX_LIMIT,
    HISTORY_SEARCH_MAX_TOTAL_CHARS,
};

const FTS_TABLE: &str = "search_messages_fts";
// Busca o triplo do limite (mínimo limite + 5): resets, mensagens vazias e outro projeto ainda são descartados.
const FETCH_MULTIPLIER: usize = 3;
const FETCH_MIN_EXTRA: usize = 5;

// FTS quando a tabela existe e devolve algo; caso contrário, LIKE termo a termo.
fn find_candidates(
    conn: &Connection,
    raw_query: &str,
    scope: &MessageScope<'_>,
    fetch_limit: usize,
) -> Result<Vec<RawMessageRow>, DbError> {
    if table_exists(conn, FTS_TABLE)? {
        let fts_hits = build_fts_query(raw_query)
            .and_then(|fts_query| search_messages_fts(conn, &fts_query, scope, fetch_limit).ok())
            .unwrap_or_default();
        if !fts_hits.is_empty() {
            return Ok(fts_hits);
        }
    }
    search_messages_like(conn, raw_query, scope, fetch_limit)
}

impl HistorySearchResponse {
    fn empty(project_id: i64, query: &str, capacity: usize) -> Self {
        Self { project_id, query: query.to_string(), total: 0, truncated: false, results: Vec::with_capacity(capacity) }
    }

    // Devolve false quando o acerto estourou o teto em caracteres do JSON e ficou de fora.
    fn push_within_budget(&mut self, hit: HistorySearchHit) -> bool {
        self.results.push(hit);
        self.total = self.results.len();
        if serialized_char_len(self) <= HISTORY_SEARCH_MAX_TOTAL_CHARS {
            return true;
        }
        self.results.pop();
        self.total = self.results.len();
        self.truncated = true;
        false
    }
}

fn to_hit(row: RawMessageRow, raw_query: &str, locale: Locale) -> Option<HistorySearchHit> {
    if is_context_reset_marker(&row.text) {
        return None;
    }
    let effective = row.effective_text(locale);
    if effective.trim().is_empty() {
        return None;
    }
    Some(HistorySearchHit {
        message_id: row.id,
        timestamp: row.created_at,
        from: row.from_agent,
        to: row.to_agent,
        channel_id: row.channel_id,
        item_id: row.item_id,
        excerpt: build_excerpt(&effective, raw_query, HISTORY_SEARCH_EXCERPT_MAX_CHARS),
    })
}

impl Db {
    pub fn history_search(&self, query: &HistorySearchQuery) -> Result<HistorySearchResponse, DbError> {
        let locale = crate::i18n::locale_from_db(self);
        let conn = self.read_conn()?;
        ensure_project_exists(&conn, query.project_id)?;
        let raw_query = query.query.trim();
        if raw_query.is_empty() {
            return Ok(HistorySearchResponse::empty(query.project_id, "", 0));
        }
        let limit = query.limit.unwrap_or(HISTORY_SEARCH_DEFAULT_LIMIT).clamp(1, HISTORY_SEARCH_MAX_LIMIT);
        let agent = normalize_opt(query.agent.as_deref());
        let card_id = normalize_opt(query.card_id.as_deref());
        let scope = MessageScope {
            project_id: query.project_id,
            reset_after_id: find_last_reset_marker_id(&conn, query.project_id, query.channel_id, card_id, agent)?,
            channel_id: query.channel_id,
            card_id,
            agent,
        };
        let fetch_limit = limit.saturating_mul(FETCH_MULTIPLIER).max(limit + FETCH_MIN_EXTRA);
        let candidates = find_candidates(&conn, raw_query, &scope, fetch_limit)?;

        let mut response = HistorySearchResponse::empty(query.project_id, raw_query, limit);
        let hits = candidates
            .into_iter()
            .filter(|row| row.project_id == query.project_id)
            .filter_map(|row| to_hit(row, raw_query, locale));
        for hit in hits.take(limit) {
            if !response.push_within_budget(hit) {
                break;
            }
        }
        Ok(response)
    }
}
