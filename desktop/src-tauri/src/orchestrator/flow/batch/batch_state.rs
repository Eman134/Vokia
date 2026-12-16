use tauri::AppHandle;

use crate::agents::{replica_of, Agent, Team};
use crate::claude::{TurnActivity, TurnUsage};
use crate::events::VokiaEvent;
use crate::orchestration::instances;
use crate::orchestrator::emit::{
    emit, reconcile_waiting,
};
use crate::orchestrator::error::{FlowError, RequestOutcome};
use crate::state::{AppState, Batch};
use crate::task::Variable;

use super::join::join_batch;
use super::settlements::{flush_batch_settlements, flush_card_settlements_if_settled};
use super::super::report_failure;

// Abre o lote de um turno do líder; o id devolvido vai nas trocas paralelas.
pub(in crate::orchestrator) fn open_batch(state: &AppState, batch: Batch) -> Result<u64, FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let id = flow.next_batch;
    flow.next_batch += 1;
    flow.batches.insert(id, batch);
    Ok(id)
}

pub(in crate::orchestrator) fn is_batch_open(state: &AppState, id: u64) -> bool {
    state
        .flow
        .lock()
        .is_ok_and(|flow| flow.batches.contains_key(&id))
}

// Objetivo e variáveis da tarefa do líder: a réplica usa o mesmo registro que o líder.
pub(in crate::orchestrator) fn batch_task(state: &AppState, batch: Option<u64>) -> Option<(String, Vec<Variable>)> {
    let id = batch?;
    let flow = state.flow.lock().ok()?;
    let open = flow.batches.get(&id)?;
    Some((open.objective.clone(), open.variables.clone()))
}

pub(super) struct BatchItemResult {
    pub(super) agent: Agent,
    pub(super) name: String,
    pub(super) text: String,
    pub(super) activity: Option<TurnActivity>,
    pub(super) usage: Option<TurnUsage>,
}

// Guarda o resultado de uma troca do lote; a última fecha o lote e vai para a junção.
#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) fn finish_item(
    app: &AppHandle,
    state: &AppState,
    team: &Team,
    batch: Option<u64>,
    agent: &Agent,
    text: String,
    activity: Option<TurnActivity>,
    usage: Option<TurnUsage>,
) {
    if let Some(id) = batch {
        settle_batch(
            app,
            state,
            id,
            Some(BatchItemResult {
                agent: agent.clone(),
                name: instances::display_name(team, agent),
                text,
                activity,
                usage,
            }),
        );
    }
}

// Fim do despacho do líder: solta a contagem própria do lote.
pub(in crate::orchestrator) fn seal_batch(app: &AppHandle, state: &AppState, batch: u64) {
    settle_batch(app, state, batch, None);
}

// Uma troca (ou o despacho) sai do lote; quando nada mais falta, a junção roda.
pub(super) fn settle_batch(
    app: &AppHandle,
    state: &AppState,
    id: u64,
    result: Option<BatchItemResult>,
) {
    let from_seal = result.is_none();
    let (done, progress) = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        let Some(open) = flow.batches.get_mut(&id) else {
            return;
        };
        if let Some(item) = result {
            open.returned.push(item.agent);
            open.results.push((item.name, item.text));
            if let Some(activity) = item.activity {
                open.activities.push(activity);
            }
            if let Some(usage) = item.usage {
                open.usages.push(usage);
            }
        }
        open.pending = open.pending.saturating_sub(1);
        if open.pending == 0 {
            let closed = flow.batches.remove(&id);
            let progress = closed.as_ref().map(|batch| progress_event(batch, true));
            (closed, progress)
        } else {
            (None, Some(progress_event(open, false)))
        }
    };
    if let Some(progress) = progress {
        let _ = emit(app, progress);
    }
    if let Some(done) = done {
        let project_id = done.project_id;
        let item_id = done.item_id.clone();
        let join_failed = if let Err(error) = join_batch(app, state, done, from_seal) {
            let _ = report_failure(app, project_id, &error);
            Some(RequestOutcome::Failed)
        } else {
            None
        };
        match item_id.as_deref() {
            Some(item) => {
                flush_card_settlements_if_settled(app, state, project_id, item, join_failed);
            }
            None => {
                flush_batch_settlements(app, state, id, join_failed);
            }
        }
        reconcile_waiting(app, state, project_id);
    }
}

// Placar do lote: quantas trocas voltaram, quantas foram despachadas e quais ainda rodam.
pub(super) fn progress_event(batch: &Batch, done: bool) -> VokiaEvent {
    let mut running = batch.started.clone();
    for returned in &batch.returned {
        if let Some(position) = running.iter().position(|agent| agent == returned) {
            running.remove(position);
        }
    }
    VokiaEvent::BatchProgress {
        project_id: batch.project_id,
        leader: batch.leader.clone(),
        item_id: batch.item_id.clone(),
        returned: batch.returned.len(),
        total: batch.dispatched.len(),
        running,
        dispatched: batch.dispatched.clone(),
        returned_agents: batch.returned.clone(),
        done,
    }
}

// Emite o placar do lote que ainda está aberto (usado depois do despacho do líder e da resposta de réplica).
pub(in crate::orchestrator) fn announce_batch(app: &AppHandle, state: &AppState, id: u64) {
    let progress = {
        let Ok(flow) = state.flow.lock() else {
            return;
        };
        flow.batches
            .get(&id)
            .map(|batch| progress_event(batch, false))
    };
    if let Some(progress) = progress {
        let _ = emit(app, progress);
    }
}

// Acesso ao lote aberto; None quando ele já fechou.
pub(in crate::orchestrator) fn with_batch<T>(state: &AppState, id: u64, action: impl FnOnce(&mut Batch) -> T) -> Option<T> {
    let mut flow = state.flow.lock().ok()?;
    flow.batches.get_mut(&id).map(action)
}

// Réplica usa o perfil do base: a política e os limites contam a delegação pelo agente base.
pub(in crate::orchestrator) fn base_agent(agent: &Agent) -> Agent {
    replica_of(agent.as_str())
        .and_then(|(base, _)| Agent::from_stored(base))
        .unwrap_or_else(|| agent.clone())
}
