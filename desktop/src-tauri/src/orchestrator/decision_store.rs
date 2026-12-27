use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{DbState, NewDecision, StoredDecision};
use crate::events::{DecisionKind, VokiaEvent};
use crate::state::{AppState, PendingDecision};

use super::emit::now_millis;
use super::error::FlowError;

pub(super) fn persist(app: &AppHandle, decision: &PendingDecision) -> Result<u64, FlowError> {
    let db = app.state::<DbState>();
    let db = db.require()?;
    let id = db.insert_decision(&NewDecision {
        project_id: decision.project_id,
        item_id: decision.item_id.as_deref(),
        agent: decision.agent.as_str(),
        kind: decision.kind.as_str(),
        title: &decision.title,
        detail: &decision.detail,
        options: &decision.options,
        questions: &decision.questions,
        request: &decision.request,
        channel_id: decision.channel_id,
        created_at: now_millis()? as i64,
    })?;
    Ok(id as u64)
}

pub(super) fn update(app: &AppHandle, id: u64, decision: &PendingDecision) -> Result<(), FlowError> {
    if let Some(db) = app.state::<DbState>().db() {
        db.update_open_decision(
            id as i64,
            decision.kind.as_str(),
            &decision.title,
            &decision.detail,
            &decision.options,
            &decision.questions,
        )?;
    }
    Ok(())
}

// Sem banco a resposta ainda segue: só o registro gravado fica aberto e volta no próximo início.
pub(super) fn resolve(app: &AppHandle, id: u64, answer: Option<&str>) -> Result<(), FlowError> {
    if let Some(db) = app.state::<DbState>().db() {
        db.resolve_decision(id as i64, answer, now_millis()? as i64)?;
    }
    Ok(())
}

pub(super) fn dismiss_item(app: &AppHandle, project_id: i64, item_id: &str) -> Result<(), FlowError> {
    if let Some(db) = app.state::<DbState>().db() {
        db.dismiss_item_decisions(project_id, item_id, now_millis()? as i64)?;
    }
    Ok(())
}

fn pending_of(stored: StoredDecision) -> Option<(u64, PendingDecision)> {
    let agent = Agent::from_stored(&stored.agent)?;
    let kind = DecisionKind::from_stored(&stored.kind)?;
    Some((
        stored.id as u64,
        PendingDecision {
            agent,
            project_id: stored.project_id,
            kind,
            title: stored.title,
            detail: stored.detail,
            request: stored.request,
            item_id: stored.item_id,
            options: stored.options,
            questions: stored.questions,
            channel_id: stored.channel_id,
            room_id: None,
        },
    ))
}

// Ao iniciar, as decisões abertas voltam à memória: o card continua esperando o usuário em vez de seguir sozinho.
// Registro com agente ou tipo que já não existe fica fechado, porque ninguém mais responderia a ele.
pub(crate) fn restore(app: &AppHandle) -> Result<(), FlowError> {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return Ok(());
    };
    let state = app.state::<AppState>();
    let now = now_millis()? as i64;
    let mut decisions = state.decisions.lock().map_err(|_| FlowError::DecisionsPoisoned)?;
    for stored in db.open_decisions()? {
        let id = stored.id;
        match pending_of(stored) {
            Some((id, pending)) => {
                decisions.insert(id, pending);
            }
            None => db.resolve_decision(id, None, now)?,
        }
    }
    Ok(())
}

pub(crate) fn pending_events(state: &AppState, project_id: Option<i64>) -> Result<Vec<VokiaEvent>, FlowError> {
    let decisions = state.decisions.lock().map_err(|_| FlowError::DecisionsPoisoned)?;
    let mut ids: Vec<&u64> = decisions
        .iter()
        .filter(|(_, decision)| project_id.is_none_or(|id| decision.project_id == id))
        .map(|(id, _)| id)
        .collect();
    ids.sort();
    Ok(ids.into_iter().map(|id| decisions[id].event(*id)).collect())
}
