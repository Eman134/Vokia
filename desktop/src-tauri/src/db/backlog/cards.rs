use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};

use super::activity_texts::ActivityTexts;
use super::agent_cards::{create_agent_card, move_agent_card, update_agent_card};
use super::constants::{ACTIVITY_TIME_FORMAT, BACKLOG_PRIORITIES, BOARD_COLUMNS, CONVERSATION_CREATED_TEXT, DEFAULT_COLUMN, DONE_COLUMN, EXECUTION_STYLES, NEW_CARD_STATE, ORIGIN_AGENT, ORIGIN_CONVERSATION, ORIGIN_USER, SENTENCE_PUNCTUATION, USER_CARD_TYPE, USER_CREATED_TEXT, USER_OWNER, USER_REQUEST_SEPARATOR};
use super::model::{Activity, AgentActor, BacklogItem, CardDraft, CardOperation, CardResult, NewCard};
use super::rows::{enrich_item_metrics, ensure_project, read_item, read_single_event_stats, to_json};
use super::sql::{INSERT_CARD_SQL, ITEM_COLUMNS};
use super::super::connection::Db;
use super::super::artifacts::artifact_id;
use super::super::error::DbError;
use super::super::history::fold_str;

pub(super) fn normalize_execution_style(
    item_id: &str,
    raw: Option<&str>,
) -> Result<Option<String>, DbError> {
    let Some(trimmed) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let lower = trimmed.to_ascii_lowercase();
    if EXECUTION_STYLES.contains(&lower.as_str()) {
        Ok(Some(lower))
    } else {
        Err(DbError::BacklogItemData {
            item_id: item_id.to_string(),
            reason: format!(
                "Modo de execução inválido ({trimmed}). Use 'team' ou 'solo'."
            ),
        })
    }
}

pub(super) fn push_card_activity(conn: &Connection, project_id: i64, id: &str, text: String) -> Result<(), DbError> {
    let mut card = find_card(conn, project_id, id)?;
    card.activity.push(activity_entry(&card.id, card.activity.len() + 1, text));
    conn.execute(
        "UPDATE backlog_items SET activity = ?3 WHERE project_id = ?1 AND id = ?2",
        params![project_id, id, to_json(id, "activity", &card.activity)?],
    )?;
    Ok(())
}

// Títulos que só diferem em caixa, acento, espaços ou pontuação final são o mesmo card.
pub(super) fn title_key(raw: &str) -> String {
    let words = fold_str(raw).split_whitespace().collect::<Vec<_>>().join(" ");
    words
        .trim_end_matches(SENTENCE_PUNCTUATION)
        .trim_end()
        .to_string()
}

pub(super) fn default_origin() -> String {
    ORIGIN_USER.to_string()
}

pub(super) fn normalized_title(raw: &str) -> Result<String, DbError> {
    let title = raw.trim();
    if title.is_empty() {
        return Err(DbError::EmptyCardTitle);
    }
    Ok(title.to_string())
}

// A mesma mensagem pode chegar em várias chamadas do turno (ou na retomada dele): só entra uma vez.
pub(super) fn appended_user_request(current: Option<&str>, incoming: Option<&str>) -> Option<String> {
    let incoming = normalized_description(incoming)?;
    match current.map(str::trim).filter(|text| !text.is_empty()) {
        None => Some(incoming),
        Some(current) if current.contains(incoming.as_str()) => None,
        Some(current) => Some(format!("{current}{USER_REQUEST_SEPARATOR}{incoming}")),
    }
}

pub(super) fn normalized_description(description: Option<&str>) -> Option<String> {
    description
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

pub(super) fn user_origin(origin: &str) -> Result<&'static str, DbError> {
    match origin {
        ORIGIN_USER => Ok(ORIGIN_USER),
        ORIGIN_CONVERSATION => Ok(ORIGIN_CONVERSATION),
        ORIGIN_AGENT => Err(DbError::AgentOriginNotAllowed),
        other => Err(DbError::InvalidBacklogOrigin(other.to_string())),
    }
}

pub fn board_column(requested: &str) -> Result<&'static str, DbError> {
    BOARD_COLUMNS
        .iter()
        .copied()
        .find(|column| column.eq_ignore_ascii_case(requested))
        .ok_or_else(|| DbError::InvalidBacklogColumn(requested.to_string()))
}

pub(super) fn parse_priority(raw: &str) -> Result<Option<&'static str>, DbError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let lowered = trimmed.to_lowercase();
    BACKLOG_PRIORITIES
        .iter()
        .copied()
        .find(|allowed| allowed.to_lowercase() == lowered)
        .map(Some)
        .ok_or_else(|| DbError::InvalidBacklogPriority(raw.to_string()))
}

pub(super) fn card_id_taken(conn: &Connection, project_id: i64, id: &str) -> Result<bool, DbError> {
    // Etapas soltas de um card apagado seguram o id: um card novo colidiria com os ids delas.
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM backlog_items WHERE project_id = ?1 AND (id = ?2 OR id LIKE ?3))",
        params![project_id, id, format!("{}.%", artifact_id(id))],
        |row| row.get(0),
    )?)
}

pub(super) fn normalize_public_id(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
        .take(12)
        .collect();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_ascii_uppercase())
    }
}

// Conta também os cards já apagados que deixaram histórico: um id reaproveitado herdaria mensagens e execuções alheias.
fn highest_card_number(conn: &Connection, project_id: i64) -> Result<i64, DbError> {
    Ok(conn.query_row(
        "SELECT COALESCE(MAX(CAST(SUBSTR(id, 2) AS INTEGER)), 0) FROM ( \
            SELECT id FROM backlog_items WHERE project_id = ?1 \
            UNION ALL SELECT item_id FROM messages WHERE project_id = ?1 \
            UNION ALL SELECT item_id FROM task_executions WHERE project_id = ?1 \
            UNION ALL SELECT item_id FROM orch_runs WHERE project_id = ?1 \
            UNION ALL SELECT item_id FROM decisions WHERE project_id = ?1 \
         ) WHERE id GLOB 'T[0-9]*'",
        [project_id],
        |row| row.get(0),
    )?)
}

pub(in crate::db) fn next_card_id(conn: &Connection, project_id: i64, _title: &str) -> Result<(String, i64), DbError> {
    let position: i64 = conn.query_row(
        "SELECT COALESCE(MAX(position), 0) + 1 FROM backlog_items WHERE project_id = ?1",
        [project_id],
        |row| row.get(0),
    )?;
    let mut n = highest_card_number(conn, project_id)? + 1;
    loop {
        let id = format!("T{n}");
        if !card_id_taken(conn, project_id, &id)? {
            return Ok((id, position));
        }
        n += 1;
    }
}

pub(super) fn ensure_title_free(conn: &Connection, project_id: i64, title: &str) -> Result<(), DbError> {
    let wanted = title_key(title);
    let mut statement = conn.prepare_cached(
        "SELECT id, title FROM backlog_items WHERE project_id = ?1 AND \"column\" <> ?2",
    )?;
    let rows = statement.query_map(params![project_id, DONE_COLUMN], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (id, existing) = row?;
        if title_key(&existing) == wanted {
            return Err(DbError::DuplicateCardTitle(id));
        }
    }
    Ok(())
}

pub(super) fn activity_entry(card_id: &str, number: usize, text: String) -> Activity {
    Activity {
        id: format!("{card_id}-{number}"),
        text,
        at: Local::now().format(ACTIVITY_TIME_FORMAT).to_string(),
    }
}

pub(super) fn fresh_card(id: &str, draft: CardDraft<'_>) -> BacklogItem {
    BacklogItem {
        id: id.to_string(),
        public_id: None,
        title: draft.title,
        kind: draft.kind.to_string(),
        state: NEW_CARD_STATE.to_string(),
        stage: None,
        triage_step: None,
        parent: None,
        feature: None,
        tags: Vec::new(),
        description: draft.description,
        plan: None,
        plan_note: None,
        user_request: None,
        children: None,
        who: draft.owner.to_string(),
        by: draft.owner.to_string(),
        is_new: Some(true),
        column: Some(DEFAULT_COLUMN.to_string()),
        priority: None,
        estimate: None,
        effort: None,
        questions: Vec::new(),
        micro: Vec::new(),
        criteria: Vec::new(),
        activity: draft.activity,
        links: draft.links,
        error: None,
        origin: draft.origin.to_string(),
        branch: None,
        worktree_path: None,
        closed_by: None,
        closed_at: None,
        auto_attempts: 0,
        sprint_id: None,
        last_activity_at: None,
        interaction_count: 0,
        review_gate: false,
        execution_style: None,
        workspace_mode: None,
    }
}

pub(super) fn insert_card(
    conn: &Connection,
    project_id: i64,
    item: &BacklogItem,
    position: i64,
) -> Result<(), DbError> {
    conn.execute(
        INSERT_CARD_SQL,
        params![
            project_id,
            item.id,
            item.title,
            item.kind,
            item.state,
            item.is_new,
            item.column.as_deref().unwrap_or(DEFAULT_COLUMN),
            item.who,
            item.by,
            item.description,
            item.origin,
            to_json(&item.id, "activity", &item.activity)?,
            to_json(&item.id, "links", &item.links)?,
            position,
            item.user_request,
        ],
    )?;
    Ok(())
}

pub(super) fn find_card(conn: &Connection, project_id: i64, id: &str) -> Result<BacklogItem, DbError> {
    let trimmed = id.trim().trim_start_matches('#');
    let mut item = conn
        .query_row(
            &format!(
                "SELECT {ITEM_COLUMNS} FROM backlog_items \
                 WHERE project_id = ?1 AND (id = ?2 OR UPPER(public_id) = UPPER(?2)) \
                 ORDER BY CASE WHEN id = ?2 THEN 0 ELSE 1 END LIMIT 1"
            ),
            params![project_id, trimmed],
            read_item,
        )
        .optional()?
        .ok_or_else(|| DbError::BacklogItemNotFound(id.to_string()))?;
    let msg_stats = read_single_event_stats(
        conn,
        "SELECT COUNT(*), MAX(created_at) FROM messages WHERE project_id = ?1 AND item_id = ?2",
        project_id,
        &item.id,
    )?;
    let handoff_stats = read_single_event_stats(
        conn,
        "SELECT COUNT(*), MAX(created_at) FROM orch_handoffs WHERE project_id = ?1 AND item_id = ?2",
        project_id,
        &item.id,
    )?;
    enrich_item_metrics(&mut item, msg_stats, handoff_stats);
    Ok(item)
}
impl Db {

    pub fn create_card(&self, project_id: i64, card: &NewCard) -> Result<BacklogItem, DbError> {
        let title = normalized_title(&card.title)?;
        let origin = user_origin(&card.origin)?;
        let text = if origin == ORIGIN_CONVERSATION {
            CONVERSATION_CREATED_TEXT
        } else {
            USER_CREATED_TEXT
        };
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let (id, position) = next_card_id(&tx, project_id, &title)?;
        let draft = CardDraft {
            title,
            kind: USER_CARD_TYPE,
            owner: USER_OWNER,
            description: normalized_description(card.description.as_deref()),
            origin,
            activity: vec![activity_entry(&id, 1, ActivityTexts::of(&tx)?.text(text))],
            links: card.links.clone(),
        };
        insert_card(&tx, project_id, &fresh_card(&id, draft), position)?;
        let stored = find_card(&tx, project_id, &id)?;
        tx.commit()?;
        Ok(stored)
    }

    pub fn apply_card_operations(
        &self,
        project_id: i64,
        actor: &AgentActor,
        operations: &[CardOperation],
    ) -> Result<Vec<CardResult>, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let mut results = Vec::with_capacity(operations.len());
        for operation in operations {
            let result = match operation {
                CardOperation::Create {
                    title,
                    description,
                    priority,
                    responsible,
                } => create_agent_card(
                    &tx,
                    project_id,
                    actor,
                    title,
                    description.as_deref(),
                    priority.as_deref(),
                    responsible.as_ref(),
                )?,
                CardOperation::Move { id, column } => {
                    move_agent_card(&tx, project_id, actor, id, column)?
                }
                CardOperation::Update {
                    id,
                    title,
                    description,
                } => update_agent_card(
                    &tx,
                    project_id,
                    actor,
                    id,
                    title.as_deref(),
                    description.as_deref(),
                )?,
            };
            results.push(result);
        }
        tx.commit()?;
        Ok(results)
    }
}
