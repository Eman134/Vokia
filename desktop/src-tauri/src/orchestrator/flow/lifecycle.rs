use std::sync::PoisonError;

use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::db::{DbState, OrchestrationSnapshot};
use crate::events::{AgentState, VokiaEvent};
use crate::state::AppState;

use super::super::emit::{emit, emit_state};
use super::super::error::FlowError;
use super::super::task_card;

// Banco ausente vira None (prompt de antes); erro de leitura do banco interrompe a troca.
pub(in crate::orchestrator) fn load_orchestration(
    app: &AppHandle,
) -> Result<Option<OrchestrationSnapshot>, FlowError> {
    let state = app.state::<DbState>();
    let Some(db) = state.db() else {
        return Ok(None);
    };
    db.orchestration()
        .map(Some)
        .map_err(FlowError::Orchestration)
}

// Os mapas só recebem inserções e remoções simples; um lock envenenado não deixa estado pela metade.
pub(crate) fn forget_project(state: &AppState, project_id: i64) {
    state
        .cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&project_id);
    state
        .decisions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|_, decision| decision.project_id != project_id);
    let mut flow = state
        .flow
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    flow.agent_states
        .retain(|(pid, _), _| *pid != project_id);
    flow.turn_waiters
        .retain(|key, _| key.project_id != project_id);
    flow.deferred_card_settlements
        .retain(|(pid, _), _| *pid != project_id);
    flow.deferred_batch_settlements.retain(|_, entries| {
        entries.retain(|entry| entry.project_id != project_id);
        !entries.is_empty()
    });
    // Projeto removido: esperas, avisos adiados e pedidos segurados não têm mais destino.
    flow.waiting.remove(&project_id);
    flow.take_deferred_wakes(|pid, _| pid == project_id);
    flow.held_requests.retain(|request| request.project_id != project_id);
    drop(flow);
    task_card::forget_project(state, project_id);
    state.console.forget_project(project_id);
    state.turn_plans.forget_project(project_id);
    state.continuations.cancel_project(project_id);
}

pub fn report_failure(
    app: &AppHandle,
    project_id: i64,
    error: &FlowError,
) -> Result<(), FlowError> {
    // Parada pedida pelo usuário não é falha: nada de alerta de erro.
    if error.is_interrupted() {
        return Ok(());
    }
    stop_with_error(app, project_id, error.user_message_in(crate::i18n::locale_from_app(app)))
}

pub(in crate::orchestrator) fn stop_with_error(
    app: &AppHandle,
    project_id: i64,
    message: String,
) -> Result<(), FlowError> {
    emit(app, VokiaEvent::Error { message })?;
    set_agents_idle(app, project_id)
}

pub(super) fn set_agents_idle(app: &AppHandle, project_id: i64) -> Result<(), FlowError> {
    let agents = match app.state::<AgentRegistry>().team() {
        Ok(team) => team.ids().cloned().collect(),
        Err(_) => vec![Agent::ember(), Agent::argo(), Agent::lumen()],
    };
    for agent in agents {
        emit_state(app, project_id, agent, AgentState::Idle, None)?;
    }
    Ok(())
}
