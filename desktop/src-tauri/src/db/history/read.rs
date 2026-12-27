use rusqlite::{params, Connection, OptionalExtension};

use crate::i18n::Locale;

use super::super::connection::Db;
use super::super::error::DbError;
use super::excerpt::serialized_char_len;
use super::model::{CrossProjectRef, HistoryReadMessage, HistoryReadQuery, HistoryReadResponse};
use super::read_pack::{apply_pagination_fields, fit_message_slice, infer_agent_from_message, make_read_message};
use super::read_work_steps::WorkStepsPage;
use super::rows::{decode_message_row, ensure_project_exists, find_last_reset_marker_id, is_context_reset_marker, normalize_opt, RawMessageRow};
use super::{HISTORY_READ_DEFAULT_LIMIT, HISTORY_READ_MAX_LIMIT, HISTORY_READ_MAX_TOTAL_CHARS};

const WORK_STEPS_RESERVED_BUDGET_CHARS: usize = 4_500;
// Mensagem maior que isso divide o orçamento: metade garantida para os work steps, o resto para o texto.
const LONG_MESSAGE_CHARS: usize = 9_000;

impl HistoryReadResponse {
    fn empty(project_id: i64, has_more: bool) -> Self {
        Self {
            project_id,
            messages: Vec::new(),
            next_offset: None,
            next_cursor: None,
            next_before_message_id: None,
            has_more,
            work_steps: Vec::new(),
            next_work_steps_offset: None,
        }
    }

    // Mesma resposta, só com `msg`: é o que se mede ao fatiar uma mensagem longa.
    fn single_message_view(&self, msg: HistoryReadMessage, has_more: bool) -> Self {
        let oldest_id = msg.message_id;
        Self {
            project_id: self.project_id,
            next_offset: msg.next_offset,
            messages: vec![msg],
            next_cursor: has_more.then(|| oldest_id.to_string()),
            next_before_message_id: has_more.then_some(oldest_id),
            has_more,
            work_steps: self.work_steps.clone(),
            next_work_steps_offset: self.next_work_steps_offset,
        }
    }

    fn reserved_work_steps_budget(&self) -> usize {
        (serialized_char_len(self) + WORK_STEPS_RESERVED_BUDGET_CHARS).min(HISTORY_READ_MAX_TOTAL_CHARS / 2)
    }
}

const MESSAGE_COLUMNS: &str = "id, project_id, from_agent, to_agent, text, created_at, channel_id, item_id, task_result";

fn load_target_message(conn: &Connection, project_id: i64, message_id: i64) -> Result<RawMessageRow, DbError> {
    let row = conn
        .query_row(&format!("SELECT {MESSAGE_COLUMNS} FROM messages WHERE id = ?1"), [message_id], decode_message_row)
        .optional()?
        .ok_or(DbError::MessageNotFound(message_id))?;
    if row.project_id != project_id {
        return Err(DbError::CrossProjectAccess(CrossProjectRef::Message(message_id)));
    }
    Ok(row)
}

fn ensure_cursor_in_project(conn: &Connection, query: &HistoryReadQuery) -> Result<(), DbError> {
    let Some(before_id) = query.before_message_id else {
        return Ok(());
    };
    let owner: Option<i64> = conn
        .query_row("SELECT project_id FROM messages WHERE id = ?1", [before_id], |row| row.get(0))
        .optional()?;
    match owner {
        Some(owner) if owner != query.project_id => Err(DbError::CrossProjectAccess(CrossProjectRef::Cursor(before_id))),
        _ => Ok(()),
    }
}

// Página mais nova primeiro; busca um a mais para saber se há mensagens anteriores.
fn load_page(
    conn: &Connection,
    query: &HistoryReadQuery,
    card: Option<&str>,
    agent: Option<&str>,
) -> Result<(Vec<RawMessageRow>, bool), DbError> {
    let reset_after_id = find_last_reset_marker_id(conn, query.project_id, query.channel_id, card, agent)?;
    let limit = query.limit.unwrap_or(HISTORY_READ_DEFAULT_LIMIT).clamp(1, HISTORY_READ_MAX_LIMIT);
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {MESSAGE_COLUMNS} FROM messages \
         WHERE project_id = ?1 \
           AND (?2 IS NULL OR id > ?2) \
           AND (?3 IS NULL OR id < ?3) \
           AND (?4 IS NULL OR channel_id = ?4) \
           AND (?5 IS NULL OR item_id = ?5) \
           AND (?6 IS NULL OR from_agent = ?6 OR to_agent = ?6) \
         ORDER BY id DESC \
         LIMIT ?7"
    ))?;
    let fetched = stmt
        .query_map(
            params![query.project_id, reset_after_id, query.before_message_id, query.channel_id, card, agent, (limit + 1) as i64],
            decode_message_row,
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let visible: Vec<RawMessageRow> = fetched.into_iter().filter(|row| !is_context_reset_marker(&row.text)).collect();
    let has_older = visible.len() > limit;
    Ok((visible.into_iter().take(limit).collect(), has_older))
}

// Mais recentes primeiro dentro do teto; se nem a mais recente cabe, ela vai fatiada a partir de `offset`.
fn pack_page_messages(
    response: &mut HistoryReadResponse,
    page: &[RawMessageRow],
    has_older: bool,
    offset: usize,
    locale: Locale,
) -> (Vec<HistoryReadMessage>, bool) {
    let mut chosen: Vec<HistoryReadMessage> = Vec::new();
    for row in page {
        let text = row.effective_text(locale);
        let chars: Vec<char> = text.chars().collect();
        chosen.push(make_read_message(row, text, chars.len(), None));
        response.messages = chosen.iter().rev().cloned().collect();
        apply_pagination_fields(response, has_older);
        if serialized_char_len(response) <= HISTORY_READ_MAX_TOTAL_CHARS {
            continue;
        }
        chosen.pop();
        if !chosen.is_empty() {
            return (chosen, true);
        }
        let has_more_single = has_older || page.len() > 1;
        let base = response.clone();
        let (fitted, _) = fit_message_slice(
            row,
            &chars,
            offset,
            &|msg| base.single_message_view(msg, has_more_single),
            HISTORY_READ_MAX_TOTAL_CHARS,
        );
        response.next_offset = fitted.next_offset;
        return (vec![fitted], page.len() > 1);
    }
    (chosen, false)
}

impl Db {
    pub fn history_read(&self, query: &HistoryReadQuery) -> Result<HistoryReadResponse, DbError> {
        let locale = crate::i18n::locale_from_db(self);
        let conn = self.read_conn()?;
        ensure_project_exists(&conn, query.project_id)?;
        let agent = normalize_opt(query.agent.as_deref());
        let card = normalize_opt(query.card_id.as_deref());
        if let Some(message_id) = query.message_id {
            let row = load_target_message(&conn, query.project_id, message_id)?;
            drop(conn);
            return self.read_single_message(query, &row, agent, card, locale);
        }
        ensure_cursor_in_project(&conn, query)?;
        let (page, has_older) = load_page(&conn, query, card, agent)?;
        drop(conn);
        self.read_page(query, &page, has_older, agent, card, locale)
    }

    // Os work steps entram antes do texto para que os dois cursores sempre avancem.
    fn read_single_message(
        &self,
        query: &HistoryReadQuery,
        row: &RawMessageRow,
        agent: Option<&str>,
        card: Option<&str>,
        locale: Locale,
    ) -> Result<HistoryReadResponse, DbError> {
        let text = row.effective_text(locale);
        let chars: Vec<char> = text.chars().collect();
        let work_steps = WorkStepsPage::load(
            self,
            query,
            agent.or_else(|| infer_agent_from_message(row)),
            card.or(row.item_id.as_deref()),
        )?;
        let mut response = HistoryReadResponse::empty(query.project_id, false);
        if !work_steps.is_empty() {
            let remaining_msg_chars = chars.len().saturating_sub(query.offset.min(chars.len()));
            let budget = if remaining_msg_chars > LONG_MESSAGE_CHARS {
                response.reserved_work_steps_budget()
            } else {
                HISTORY_READ_MAX_TOTAL_CHARS
            };
            work_steps.pack_at_least_one(&mut response, budget);
        }
        let base = response.clone();
        let (fitted, _) = fit_message_slice(
            row,
            &chars,
            query.offset,
            &|msg| base.single_message_view(msg, false),
            HISTORY_READ_MAX_TOTAL_CHARS,
        );
        response.next_offset = fitted.next_offset;
        response.messages.push(fitted);
        work_steps.top_up(&mut response);
        Ok(response)
    }

    fn read_page(
        &self,
        query: &HistoryReadQuery,
        page: &[RawMessageRow],
        has_older: bool,
        agent: Option<&str>,
        card: Option<&str>,
        locale: Locale,
    ) -> Result<HistoryReadResponse, DbError> {
        let work_steps = WorkStepsPage::load(self, query, agent, card)?;
        let mut response = HistoryReadResponse::empty(query.project_id, has_older);
        if !work_steps.is_empty() {
            let budget =
                if page.is_empty() { HISTORY_READ_MAX_TOTAL_CHARS } else { response.reserved_work_steps_budget() };
            work_steps.pack(&mut response, budget);
        }
        let (mut chosen, dropped_for_budget) = pack_page_messages(&mut response, page, has_older, query.offset, locale);
        chosen.reverse();
        response.messages = chosen;
        apply_pagination_fields(&mut response, has_older || dropped_for_budget);
        work_steps.top_up(&mut response);
        Ok(response)
    }
}
