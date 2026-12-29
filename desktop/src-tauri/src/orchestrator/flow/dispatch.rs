use std::collections::VecDeque;
use std::time::{Duration, Instant};

use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::db::OrchestrationSnapshot;
use crate::events::Speaker;
use crate::i18n::locale_from_app;
use crate::orchestration::instances;
use crate::orchestration::snapshot::placement_of;
use crate::session_key::SessionKey;
use crate::state::{
    ActiveDelegation, AppState, RequestContext, WaitingDelegation, WaitingReason, DEFAULT_DELEGATION_PING_SECS,
    MAX_DELEGATION_PING_SECS, MIN_DELEGATION_PING_SECS,
};

use super::super::emit::{emit_feed_note_scoped, now_millis};
use super::super::error::{FlowError, RequestOutcome};
use super::super::runs::is_agent_paused;
use super::super::{economy, task_card};
use super::job_queue::push_pending_job;
use super::lifecycle::report_failure;
use super::runner::run_flow;
use super::stop::{abandon_flow, abandon_pre_flow};
use super::workspace::{worktree_wait, WorktreeWait};

// Delegação paralela: uma instância ociosa do base; todas ocupadas, fila da instância base; no teto de max_parallel, espera no projeto (nada se perde).
#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) fn dispatch_request(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    base: &Agent,
    request: &str,
    context: RequestContext,
    max_instances: i64,
    max_parallel: i64,
) -> Result<(), FlowError> {
    let parallel = RequestContext {
        parallel: true,
        ..context
    };
    // Conta a troca no lote antes de qualquer caminho (inicia, fila ou espera), para a junção não sair cedo.
    if let Some(batch) = parallel.batch {
        let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
        if let Some(open) = flow.batches.get_mut(&batch) {
            open.pending += 1;
            open.dispatched.push(base.clone());
        }
    }
    start_dispatch(app, state, project_id, base, request, parallel, max_instances, max_parallel, true)
}

// Delegação do orquestrador: o líder roda a cadeia inteira no próprio fluxo (é ele quem espera os ajudantes),
// enquanto quem delegou fica livre. Mesmas regras de instância, teto e espera de `dispatch_request`.
#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) fn dispatch_flow(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    base: &Agent,
    request: &str,
    context: RequestContext,
    max_instances: i64,
    max_parallel: i64,
) -> Result<(), FlowError> {
    start_dispatch(app, state, project_id, base, request, context, max_instances, max_parallel, true)
}

// Aviso roda o agente e devolve a resposta a quem avisou. Mantém o item_id/channel_id para estado e
// mensagens ficarem na thread/canal certos; `feedback = true` impede que o aviso encerre ou valide o fluxo do card.
#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) fn dispatch_notice(
    app: &AppHandle,
    state: &AppState,
    snapshot: Option<&OrchestrationSnapshot>,
    project_id: i64,
    from: &Agent,
    to: &Agent,
    request: &str,
    run_id: Option<u64>,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> Result<(), FlowError> {
    let mut context = RequestContext::new(run_id, item_id.map(str::to_string), channel_id);
    context.reply_to = Some(from.clone());
    context.feedback = true;
    dispatch_request(
        app,
        state,
        project_id,
        to,
        request,
        context,
        max_instances_of(state, snapshot, to),
        economy::max_parallel_of(state, snapshot),
    )
}

pub(super) fn max_instances_of(state: &AppState, snapshot: Option<&OrchestrationSnapshot>, agent: &Agent) -> i64 {
    snapshot
        .and_then(|snapshot| placement_of(snapshot, agent))
        .map_or(1, |placement| state.economy.max_instances_of(placement.max_instances))
}

fn paused_reason(app: &AppHandle, project_id: i64, base: &Agent, context: &RequestContext) -> Option<WaitingReason> {
    if is_agent_paused(app, project_id, base) {
        Some(WaitingReason::Paused)
    } else if task_card::is_item_paused(app, project_id, context.item_id.as_deref()) {
        Some(WaitingReason::TaskPaused)
    } else {
        None
    }
}

fn announce_worktree_wait(app: &AppHandle, project_id: i64, wait: &WorktreeWait) -> Result<(), FlowError> {
    let Some(leader) = Agent::from_stored(&wait.leader) else {
        return Ok(());
    };
    let text = crate::i18n::format(
        locale_from_app(app),
        "orchestrator.worktreeWait",
        &[("item", &wait.item_id), ("max", &wait.max.to_string())],
    );
    emit_feed_note_scoped(
        app,
        project_id,
        Speaker::from(leader),
        &text,
        now_millis()?,
        None,
        Some(&wait.item_id),
    )
}

fn enqueue_waiting(state: &AppState, project_id: i64, waiting: WaitingDelegation) -> Result<(), FlowError> {
    state
        .flow
        .lock()
        .map_err(|_| FlowError::QueuePoisoned)?
        .enqueue_waiting(project_id, waiting);
    Ok(())
}

// Segue o despacho já contado no lote; `announce` avisa o líder só na primeira espera por worktree.
#[allow(clippy::too_many_arguments)]
pub(super) fn start_dispatch(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    base: &Agent,
    request: &str,
    parallel: RequestContext,
    max_instances: i64,
    max_parallel: i64,
    announce: bool,
) -> Result<(), FlowError> {
    let waiting = |context: RequestContext, reason| WaitingDelegation::new(base.clone(), request.to_string(), context, reason);
    if let Some(reason) = paused_reason(app, project_id, base, &parallel) {
        let item_id = parallel.item_id.clone();
        enqueue_waiting(state, project_id, waiting(parallel, reason))?;
        if let Some(item_id) = item_id.as_deref() {
            task_card::schedule_publish(app, project_id, item_id);
        }
        return Ok(());
    }
    if let Some(wait) = worktree_wait(app, state, project_id, &parallel)? {
        if announce {
            announce_worktree_wait(app, project_id, &wait)?;
        }
        return enqueue_waiting(state, project_id, waiting(parallel, WaitingReason::WorktreeLimit));
    }
    let key_of = |agent: &Agent| SessionKey {
        project_id,
        agent: agent.clone(),
    };
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let Some(agent) = instances::pick_with_affinity(
        base,
        max_instances,
        |agent| {
            let key = key_of(agent);
            flow.pending.contains_key(&key) || flow.running.contains_key(&key)
        },
        |agent| {
            parallel
                .item_id
                .as_deref()
                .is_some_and(|item| state.turn_plans.get(agent, Some(project_id), Some(item)).is_some())
        },
    ) else {
        let key = key_of(base);
        let pending = flow.pending.entry(key.clone()).or_default();
        push_pending_job(app, pending, &key, request.to_string(), parallel);
        return Ok(());
    };
    if flow.active_running_count(project_id) >= max_parallel {
        flow.enqueue_waiting(project_id, waiting(parallel, WaitingReason::MaxParallel));
        return Ok(());
    }
    let key = key_of(&agent);
    flow.pending.insert(key.clone(), VecDeque::new());
    flow.active_delegations.insert(
        (project_id, agent.clone(), parallel.item_id.clone()),
        new_delegation(project_id, &agent, &parallel),
    );
    drop(flow);
    spawn_flow(app, key, request.to_string(), parallel);
    Ok(())
}

pub(super) fn new_delegation(project_id: i64, to_agent: &Agent, context: &RequestContext) -> ActiveDelegation {
    ActiveDelegation {
        project_id,
        to_agent: to_agent.clone(),
        item_id: context.item_id.clone(),
        created_at: Instant::now(),
        ping_interval: Duration::from_secs(
            context
                .ping_seconds
                .unwrap_or(DEFAULT_DELEGATION_PING_SECS)
                .clamp(MIN_DELEGATION_PING_SECS, MAX_DELEGATION_PING_SECS),
        ),
        activated: false,
        retries: 0,
        batch: context.batch,
    }
}

// A sessão já está reservada em pending: o fluxo roda em background e, se falhar, solta a reserva.
pub(super) fn spawn_flow(app: &AppHandle, key: SessionKey, request: String, context: RequestContext) {
    start_flow(app, key, request, context, FailureReport::Feed);
}

// Quem espera o resultado também roda o fluxo numa task própria: aninhado na chamada MCP, ele estoura a pilha.
pub(super) async fn run_flow_apart(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    request: String,
    context: RequestContext,
) -> Result<RequestOutcome, FlowError> {
    let item_id = context.item_id.clone();
    match start_flow(app, key.clone(), request, context, FailureReport::Caller).await {
        Ok(result) => result,
        Err(error) => {
            abandon_flow(app, state, &key, item_id.as_deref());
            Err(FlowError::Task(error))
        }
    }
}

#[derive(Clone, Copy)]
enum FailureReport {
    Feed,
    Caller,
}

impl FailureReport {
    fn publish(self, app: &AppHandle, project_id: i64, error: &FlowError) {
        if matches!(self, FailureReport::Feed) {
            let _ = report_failure(app, project_id, error);
        }
    }
}

fn start_flow(
    app: &AppHandle,
    key: SessionKey,
    request: String,
    context: RequestContext,
    report: FailureReport,
) -> JoinHandle<Result<RequestOutcome, FlowError>> {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let project_id = key.project_id;
        let state = app.state::<AppState>();
        let item_id = context.item_id.clone();
        let batch_id = context.batch;
        let run_id = context.run_id;
        let team = match app
            .state::<AgentRegistry>()
            .team_for(locale_from_app(&app))
        {
            Ok(team) => team,
            Err(error) => {
                let error = FlowError::Team(error);
                report.publish(&app, project_id, &error);
                abandon_pre_flow(&app, &state, &key, item_id.as_deref(), batch_id, run_id);
                return Err(error);
            }
        };
        let result = run_flow(&app, &state, key.clone(), &request, context, &team).await;
        if let Err(error) = &result {
            report.publish(&app, project_id, error);
            abandon_flow(&app, &state, &key, item_id.as_deref());
        }
        result
    })
}
