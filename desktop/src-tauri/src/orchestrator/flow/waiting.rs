use tauri::AppHandle;

use crate::agents::Agent;
use crate::state::{AppState, WaitingDelegation};

use super::super::error::RequestOutcome;
use super::super::runs::is_agent_paused;
use super::super::{economy, task_card};
use super::batch::{close_branch, flush_card_settlements_if_settled, mark_deferred_failed, seal_batch, settle_or_defer_runs};
use super::dispatch::{max_instances_of, start_dispatch};
use super::lifecycle::{load_orchestration, report_failure};

pub(crate) fn drain_waiting_for_project(app: &AppHandle, state: &AppState, project_id: i64) {
    drain_waiting(app, state, project_id);
}

// Um card saiu de In progress, possivelmente em outro projeto: toda fila de espera tenta de novo.
pub(in crate::orchestrator) fn drain_all_waiting(app: &AppHandle, state: &AppState) {
    let projects: Vec<i64> = state
        .flow
        .lock()
        .map(|flow| {
            flow.waiting
                .iter()
                .filter(|(_, queue)| !queue.is_empty())
                .map(|(project_id, _)| *project_id)
                .collect()
        })
        .unwrap_or_default();
    for project_id in projects {
        drain_waiting(app, state, project_id);
    }
}

// Ao fim de um fluxo, as delegações que esperavam o teto (ou worktree livre) entram enquanto houver vaga.
// Cada espera é tentada uma vez por chamada: a que continua bloqueada volta ao fim da fila.
pub(super) fn drain_waiting(app: &AppHandle, state: &AppState, project_id: i64) {
    let snapshot = match load_orchestration(app) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            let _ = report_failure(app, project_id, &error);
            return;
        }
    };
    let max_parallel = economy::max_parallel_of(state, snapshot.as_ref());
    let queued = state
        .flow
        .lock()
        .ok()
        .and_then(|flow| flow.waiting.get(&project_id).map(|queue| queue.len()))
        .unwrap_or(0);
    for _ in 0..queued {
        if !has_room(state, project_id, max_parallel) {
            return;
        }
        let Some(waiting) = state.flow.lock().ok().and_then(|mut flow| flow.pop_waiting(project_id)) else {
            return;
        };
        if is_still_paused(app, project_id, &waiting) {
            if let Ok(mut flow) = state.flow.lock() {
                flow.enqueue_waiting(project_id, waiting);
            }
            continue;
        }
        let max_instances = max_instances_of(state, snapshot.as_ref(), &waiting.base);
        let failed = FailedWaiting {
            base: waiting.base.clone(),
            item_id: waiting.context.item_id.clone(),
            batch_id: waiting.context.batch,
            run_id: waiting.context.run_id,
        };
        if let Err(error) = start_dispatch(
            app,
            state,
            project_id,
            &waiting.base,
            &waiting.text,
            waiting.context,
            max_instances,
            max_parallel,
            false,
        ) {
            let _ = report_failure(app, project_id, &error);
            failed.settle(app, state, project_id);
            return;
        }
    }
}

fn is_still_paused(app: &AppHandle, project_id: i64, waiting: &WaitingDelegation) -> bool {
    is_agent_paused(app, project_id, &waiting.base)
        || task_card::is_item_paused(app, project_id, waiting.context.item_id.as_deref())
}

fn has_room(state: &AppState, project_id: i64, max_parallel: i64) -> bool {
    state
        .flow
        .lock()
        .is_ok_and(|flow| flow.active_running_count(project_id) < max_parallel)
}

// Espera que falhou ao entrar: fecha o que ela tinha aberto (run, ramo do card e lote) como falha.
struct FailedWaiting {
    base: Agent,
    item_id: Option<String>,
    batch_id: Option<u64>,
    run_id: Option<u64>,
}

impl FailedWaiting {
    fn settle(self, app: &AppHandle, state: &AppState, project_id: i64) {
        let item_id = self.item_id.as_deref();
        if let Some(id) = self.run_id {
            let _ = settle_or_defer_runs(
                app,
                state,
                project_id,
                &self.base,
                item_id,
                self.batch_id,
                &[id],
                RequestOutcome::Failed,
            );
        }
        mark_deferred_failed(state, project_id, item_id, self.batch_id);
        if let Some(item) = item_id {
            close_branch(state, project_id, item, true);
        }
        if let Some(batch) = self.batch_id {
            seal_batch(app, state, batch);
        }
        if let Some(item) = item_id {
            flush_card_settlements_if_settled(app, state, project_id, item, Some(RequestOutcome::Failed));
        }
    }
}
