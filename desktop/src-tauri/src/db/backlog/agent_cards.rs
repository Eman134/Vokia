use rusqlite::{params, Connection};

use crate::agents::Team;
use crate::events::Agent;

use super::cards::{activity_entry, appended_user_request, board_column, ensure_title_free, find_card, fresh_card, insert_card, next_card_id, normalized_description, normalized_title, title_key};
use super::constants::{AGENT_CARD_TYPE, AGENT_FORBIDDEN_COLUMNS, DEFAULT_COLUMN, DONE_COLUMN, IN_PROGRESS_COLUMN, ORIGIN_AGENT, READY_COLUMN, FLOW_WORD, TRIAGE_CARD_STATE, USER_ACTOR_NAME, USER_REQUEST_EDIT_LABEL};
use super::model::{AgentActor, BacklogItem, CardDraft, CardOutcome, CardResponsible, CardResult};
use super::plans::validate_item;
use super::rows::to_json;
use super::super::error::DbError;

// O flow padrão se chama "Flow": sem este cuidado o texto sai "para o flow Flow".
pub(super) fn created_for_flow(actor: &str, flow_name: &str, leader: &str) -> String {
    let name = flow_name.trim();
    let mut words = name.split_whitespace();
    let starts_with_word = words.next().is_some_and(|word| word.eq_ignore_ascii_case(FLOW_WORD));
    let flow = match (starts_with_word, words.next()) {
        (true, None) => FLOW_WORD.to_string(),
        (true, Some(_)) => name.to_string(),
        (false, _) => format!("{FLOW_WORD} {name}"),
    };
    format!("{actor} criou o card para o {flow} (líder {leader}).")
}

pub(super) fn create_agent_card(
    conn: &Connection,
    project_id: i64,
    actor: &AgentActor,
    title: &str,
    description: Option<&str>,
    responsible: Option<&CardResponsible>,
) -> Result<CardResult, DbError> {
    let title = normalized_title(title)?;
    ensure_title_free(conn, project_id, &title).map_err(|error| match error {
        DbError::DuplicateCardTitle(id) if actor.current_card.as_deref() == Some(id.as_str()) => {
            DbError::CurrentCardTitle(id)
        }
        other => other,
    })?;
    let (id, position) = next_card_id(conn, project_id, &title)?;
    let (owner, created) = match responsible {
        Some(responsible) => (
            responsible.leader.as_str(),
            created_for_flow(&actor.name, &responsible.team_name, &responsible.leader_name),
        ),
        None => (
            actor.id.as_str(),
            format!("{} criou o card na conversa.", actor.name),
        ),
    };
    let draft = CardDraft {
        title: title.clone(),
        kind: AGENT_CARD_TYPE,
        owner,
        description: normalized_description(description),
        origin: ORIGIN_AGENT,
        activity: vec![activity_entry(&id, 1, created)],
        links: Vec::new(),
    };
    let mut item = fresh_card(&id, draft);
    item.state = TRIAGE_CARD_STATE.to_string();
    item.user_request = normalized_description(actor.user_request.as_deref());
    insert_card(conn, project_id, &item, position)?;
    Ok(CardResult {
        id,
        title,
        column: DEFAULT_COLUMN.to_string(),
        outcome: CardOutcome::Created,
    })
}

pub(super) fn move_agent_card(
    conn: &Connection,
    project_id: i64,
    actor: &AgentActor,
    id: &str,
    requested_column: &str,
) -> Result<CardResult, DbError> {
    let column = board_column(requested_column)?;
    if AGENT_FORBIDDEN_COLUMNS.contains(&column) {
        return Err(DbError::AgentForbiddenColumn(column.to_string()));
    }
    let mut card = find_card(conn, project_id, id)?;
    validate_item(&card)?;
    let current = card
        .column
        .clone()
        .unwrap_or_else(|| DEFAULT_COLUMN.to_string());
    ensure_agent_can_change(&card, &current, actor)?;
    if current == column {
        return Ok(CardResult {
            id: card.id,
            title: card.title,
            column: current,
            outcome: CardOutcome::Unchanged,
        });
    }
    let text = format!("{} moveu de {current} para {column}.", actor.name);
    card.activity
        .push(activity_entry(&card.id, card.activity.len() + 1, text));
    conn.execute(
        "UPDATE backlog_items SET \"column\" = ?3, activity = ?4, \
            cycle_started_at = CASE WHEN ?3 = ?5 THEN CAST(unixepoch('subsec') * 1000 AS INTEGER) \
                ELSE cycle_started_at END \
         WHERE project_id = ?1 AND id = ?2",
        params![
            project_id,
            card.id,
            column,
            to_json(&card.id, "activity", &card.activity)?,
            IN_PROGRESS_COLUMN,
        ],
    )?;
    Ok(CardResult {
        id: card.id,
        title: card.title,
        column: column.to_string(),
        outcome: CardOutcome::Moved,
    })
}

// Card fechado ou de outro agente não muda por ferramenta; vale para mover e para editar.
pub(super) fn ensure_agent_can_change(
    card: &BacklogItem,
    current_column: &str,
    actor: &AgentActor,
) -> Result<(), DbError> {
    if current_column == DONE_COLUMN {
        return Err(DbError::CardClosed(card.id.clone()));
    }
    // O Ember orquestra o projeto: move e edita cards de qualquer agente. Continua nas colunas que a ferramenta
    // já libera e fora de Done; a atividade do card guarda quem fez a ação.
    let owned =
        actor.id == Agent::ember()
            || card.who == actor.id.as_str()
            || actor.current_card.as_deref() == Some(card.id.as_str());
    if !owned {
        return Err(DbError::CardNotOwned(card.id.clone()));
    }
    Ok(())
}

// Trocar um responsável já definido cabe ao Ember ou ao próprio responsável atual.
pub(super) fn may_reassign(requester: Option<&Agent>, current: &str) -> bool {
    match requester {
        None => true,
        Some(requester) => *requester == Agent::ember() || requester.as_str() == current,
    }
}

pub(super) fn responsible_change_text(
    team: &Team,
    requester: Option<&Agent>,
    previous: &str,
    next: &Agent,
    unassigned: bool,
) -> String {
    let actor = match requester {
        Some(requester) => team.name_of(requester),
        None => USER_ACTOR_NAME,
    };
    let next = team.name_of(next);
    if unassigned {
        return format!("{actor} definiu o responsável como {next}.");
    }
    let previous = match Agent::from_stored(previous) {
        Some(agent) => team.name_of(&agent).to_string(),
        None => previous.to_string(),
    };
    format!("{actor} trocou o responsável de {previous} para {next}.")
}

// Descrição vazia não apaga a atual; título só muda para um que nenhum card aberto use.
pub(super) fn update_agent_card(
    conn: &Connection,
    project_id: i64,
    actor: &AgentActor,
    id: &str,
    title: Option<&str>,
    description: Option<&str>,
) -> Result<CardResult, DbError> {
    let mut card = find_card(conn, project_id, id)?;
    validate_item(&card)?;
    let current = card
        .column
        .clone()
        .unwrap_or_else(|| DEFAULT_COLUMN.to_string());
    if current == READY_COLUMN {
        return Err(DbError::CardInReady(card.id));
    }
    ensure_agent_can_change(&card, &current, actor)?;
    let new_title = title.map(normalized_title).transpose()?;
    let new_description = normalized_description(description);
    let title_changes = new_title.as_ref().is_some_and(|new| *new != card.title);
    let description_changes =
        new_description.is_some() && new_description.as_deref() != card.description.as_deref();
    let new_request = appended_user_request(card.user_request.as_deref(), actor.user_request.as_deref());
    let request_changes = new_request.is_some();
    if title_changes {
        let new = new_title.as_deref().unwrap_or_default();
        if title_key(new) != title_key(&card.title) {
            ensure_title_free(conn, project_id, new)?;
        }
    }
    if !title_changes && !description_changes && !request_changes {
        return Ok(CardResult {
            id: card.id,
            title: card.title,
            column: current,
            outcome: CardOutcome::Unchanged,
        });
    }
    let mut edited = Vec::new();
    if title_changes {
        card.title = new_title.unwrap_or_default();
        edited.push("o título");
    }
    if description_changes {
        card.description = new_description;
        edited.push("a descrição");
    }
    if let Some(request) = new_request {
        card.user_request = Some(request);
        edited.push(USER_REQUEST_EDIT_LABEL);
    }
    let text = format!("{} editou {}.", actor.name, edited.join(" e "));
    card.activity
        .push(activity_entry(&card.id, card.activity.len() + 1, text));
    conn.execute(
        "UPDATE backlog_items SET title = ?3, description = ?4, activity = ?5, user_request = ?6 \
         WHERE project_id = ?1 AND id = ?2",
        params![
            project_id,
            card.id,
            card.title,
            card.description,
            to_json(&card.id, "activity", &card.activity)?,
            card.user_request,
        ],
    )?;
    Ok(CardResult {
        id: card.id,
        title: card.title,
        column: current,
        outcome: CardOutcome::Updated,
    })
}
