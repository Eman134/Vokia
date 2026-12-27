use std::sync::atomic::{AtomicU64, Ordering};

use tauri::AppHandle;

use crate::agents::Agent;
use crate::mcp::SlotDecision;
use crate::state::{AppState, PendingDecision};

use super::decision_dedup::{reconcile_open_decision, DecisionOpenAction};
use super::emit::emit;
use super::error::FlowError;
use super::markers::{parse_decision, ParsedDecision};

const EPHEMERAL_DECISION_ID_BASE: u64 = 900_000_000;

static NEXT_DECISION_ID: AtomicU64 = AtomicU64::new(EPHEMERAL_DECISION_ID_BASE);

// O agente pode pedir a decisão pela linha #decisao em vez da ferramenta. Linha malformada fica no texto:
// na thread não há novo turno para devolver a recusa ao agente.
pub(super) fn split_marked_decision(reply: String) -> (String, Option<SlotDecision>) {
    match parse_decision(&reply) {
        Some(ParsedDecision { decision: Ok(decision), visible }) => {
            let visible = visible.trim();
            let text = if visible.is_empty() { &decision.title } else { visible }.to_string();
            (text, Some(decision))
        }
        _ => (reply, None),
    }
}

pub(super) fn publish_ephemeral_decision(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    project_id: i64,
    room_id: &str,
    user_text: &str,
    decision: SlotDecision,
) -> Result<u64, FlowError> {
    let incoming = PendingDecision {
        agent: agent.clone(),
        project_id,
        kind: decision.kind,
        title: decision.title,
        detail: decision.detail,
        request: user_text.to_string(),
        item_id: None,
        options: decision.options,
        questions: decision.questions,
        channel_id: None,
        room_id: Some(room_id.to_string()),
    };
    let (id, event) = {
        let mut open = state
            .decisions
            .lock()
            .map_err(|_| FlowError::DecisionsPoisoned)?;
        match reconcile_open_decision(&mut open, incoming) {
            DecisionOpenAction::Duplicate(existing_id) => return Ok(existing_id),
            DecisionOpenAction::Merged(existing_id, updated) => (existing_id, updated.event(existing_id)),
            DecisionOpenAction::Create(pending) => {
                let id = NEXT_DECISION_ID.fetch_add(1, Ordering::SeqCst);
                let event = pending.event(id);
                open.insert(id, pending);
                (id, event)
            }
        }
    };
    emit(app, event)?;
    Ok(id)
}

#[cfg(test)]
#[path = "../../tests/ephemeral_decision_tests.rs"]
mod tests;
