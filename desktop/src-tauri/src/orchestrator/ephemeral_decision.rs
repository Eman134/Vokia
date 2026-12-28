use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::AppHandle;

use crate::agents::Agent;
use crate::events::{DecisionKind, VokiaEvent};
use crate::mcp::SlotDecision;
use crate::state::{AppState, PendingDecision};

use super::command_consent;
use super::decision_dedup::{reconcile_open_decision, DecisionOpenAction};
use super::emit::emit;
use super::error::FlowError;
use super::fallback::is_switch_decision;
use super::markers::{parse_decision, ParsedDecision};

const EPHEMERAL_DECISION_ID_BASE: u64 = 1_000_000_000_000;
const EPHEMERAL_DECISION_TS_MOD: u64 = 1_000_000_000;
const EPHEMERAL_DECISION_TS_STRIDE: u64 = 1_000;

static NEXT_DECISION_ID: OnceLock<AtomicU64> = OnceLock::new();

fn next_ephemeral_decision_id() -> u64 {
    let counter = NEXT_DECISION_ID.get_or_init(|| {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let seed = EPHEMERAL_DECISION_ID_BASE + (now_ms % EPHEMERAL_DECISION_TS_MOD) * EPHEMERAL_DECISION_TS_STRIDE;
        AtomicU64::new(seed)
    });
    counter.fetch_add(1, Ordering::SeqCst)
}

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
                let id = next_ephemeral_decision_id();
                let event = pending.event(id);
                open.insert(id, pending);
                (id, event)
            }
        }
    };
    emit(app, event)?;
    crate::shell::sync_user_attention(app, true);
    Ok(id)
}

// Quando o usuário continua escrevendo diretamente na thread, fecha decisões conversacionais antigas
// daquela mesma thread (ex.: "Aprovar commit?" já respondido em texto), evitando cliques tardios na thread errada.
pub(crate) fn resolve_room_decisions_on_user_message(
    app: &AppHandle,
    state: &AppState,
    room_id: &str,
    reply: &str,
) {
    let ids = {
        let Ok(open) = state.decisions.lock() else {
            return;
        };
        room_decisions_to_close(&open, room_id)
    };
    let mut resolved_any = false;
    for id in ids {
        if command_consent::is_pending(state, id).unwrap_or(false) {
            continue;
        }
        let removed = state
            .decisions
            .lock()
            .ok()
            .and_then(|mut open| open.remove(&id));
        if removed.is_some() {
            resolved_any = true;
            let _ = emit(
                app,
                VokiaEvent::DecisionResolved {
                    id,
                    answer: Some(reply.to_string()),
                },
            );
        }
    }
    if resolved_any {
        crate::shell::sync_user_attention(app, false);
    }
}

fn room_decisions_to_close(
    open: &std::collections::HashMap<u64, PendingDecision>,
    room_id: &str,
) -> Vec<u64> {
    let mut ids: Vec<u64> = open
        .iter()
        .filter(|(_, d)| {
            d.room_id.as_deref() == Some(room_id)
                && !is_switch_decision(&d.request)
                && matches!(
                    d.kind,
                    DecisionKind::Pergunta
                        | DecisionKind::Escolha
                        | DecisionKind::Aprovacao
                        | DecisionKind::Revisao
                        | DecisionKind::AcaoManual
                )
        })
        .map(|(&id, _)| id)
        .collect();
    ids.sort_unstable();
    ids
}

#[cfg(test)]
#[path = "../../tests/ephemeral_decision_tests.rs"]
mod tests;
