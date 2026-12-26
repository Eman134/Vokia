use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{
    parse_activity_timestamp_ms, plan_stage_number, BacklogItem, Criterion, Db, DbState, LinkedArtifact, StoredDecision,
    TaskCardUpdate, TaskExecution, OUTCOME_DONE, OUTCOME_FAILED,
};
use crate::events::{AgentState, Speaker, VokiaEvent};
use crate::session_key::SessionKey;
use crate::state::{AppState, RequestContext};

use super::emit::{emit, now_millis};
use super::error::FlowError;
use super::task_card_updates;

// Agrupa as rajadas de eventos de um mesmo card (estado de agente, etapa, quadro) num único card publicado.
const PUBLISH_DEBOUNCE: Duration = Duration::from_millis(150);
pub(super) const IN_REVIEW_COLUMN: &str = "In review";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskPhase {
    Fila,
    Executando,
    Pausando,
    Pausada,
    AguardandoVoce,
    Revisao,
    Concluida,
    Parada,
    Falhou,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskCardStage {
    pub id: String,
    pub title: String,
    pub who: String,
    pub column: Option<String>,
    pub state: Option<String>,
    pub review_gate: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskCardAgent {
    pub agent: Agent,
    pub item_id: String,
    pub state: AgentState,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskCardMilestone {
    pub item_id: String,
    pub text: String,
    pub at: i64,
}

// O que o card mostra da task e fica guardado quando ele congela na conversa.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskCardFace {
    pub phase: TaskPhase,
    pub title: String,
    pub criteria_done: usize,
    pub criteria_total: usize,
    pub criteria: Vec<Criterion>,
    pub stages: Vec<TaskCardStage>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskCardSnapshot {
    pub execution: TaskExecution,
    #[serde(flatten)]
    pub face: TaskCardFace,
    pub column: Option<String>,
    pub active: Vec<TaskCardAgent>,
    pub decisions: Vec<StoredDecision>,
    pub artifacts: Vec<LinkedArtifact>,
    pub milestones: Vec<TaskCardMilestone>,
    pub updates: Vec<TaskCardUpdate>,
}

// Pedido automático (etapa seguinte, junção de lote) segurado enquanto o card está pausado.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PausedRequest {
    pub project_id: i64,
    pub root_item: String,
    pub from: Speaker,
    pub recipient: Agent,
    pub text: String,
    pub context: RequestContext,
}

#[derive(Default)]
pub struct TaskCardQueue {
    dirty: Mutex<HashSet<(i64, String)>>,
    scheduled: AtomicBool,
    publishing: Mutex<()>,
    paused: Mutex<Vec<PausedRequest>>,
}

// Etapa de plano pertence à execução do card pai.
pub(crate) fn execution_root(db: &Db, project_id: i64, item_id: &str) -> String {
    match db.read_card(project_id, item_id) {
        Ok(card) => card
            .parent
            .filter(|parent| plan_stage_number(parent, item_id).is_some())
            .unwrap_or(card.id),
        Err(_) => item_id.to_string(),
    }
}

pub(crate) fn schedule_publish(app: &AppHandle, project_id: i64, item_id: &str) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if let Ok(mut dirty) = state.task_cards.dirty.lock() {
        dirty.insert((project_id, item_id.to_string()));
    }
    if state.task_cards.scheduled.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(PUBLISH_DEBOUNCE).await;
        let state = app.state::<AppState>();
        // Liberar antes de esvaziar: um card marcado durante a publicação agenda a próxima rodada.
        state.task_cards.scheduled.store(false, Ordering::Release);
        let items: Vec<(i64, String)> = state
            .task_cards
            .dirty
            .lock()
            .map(|mut dirty| dirty.drain().collect())
            .unwrap_or_default();
        let db_state = app.state::<DbState>();
        let Some(db) = db_state.db() else {
            return;
        };
        // Duas rodadas ao mesmo tempo gravariam o mesmo envio duas vezes na conversa.
        let _publishing = state.task_cards.publishing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut roots = HashSet::new();
        for (project_id, item_id) in items {
            let root = execution_root(db, project_id, &item_id);
            if roots.insert((project_id, root.clone())) {
                let _ = publish_now(&app, project_id, &root);
            }
        }
    });
}

// Quadro mudou: abre ou fecha execuções conforme a coluna dos cards e republica os cards em andamento.
pub(crate) fn on_backlog_changed(app: &AppHandle, project_id: i64) {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    let Ok(now) = now_millis() else {
        return;
    };
    let mut items = db.sync_task_executions(project_id, now as i64).unwrap_or_default();
    if let Ok(open) = db.open_executions(project_id) {
        items.extend(open.into_iter().map(|execution| execution.item_id));
    }
    for item_id in items {
        schedule_publish(app, project_id, &item_id);
    }
}

fn publish_now(app: &AppHandle, project_id: i64, root: &str) -> Result<(), FlowError> {
    let db_state = app.state::<DbState>();
    let db = db_state.require()?;
    let Some(execution) = db.executions_of(project_id, root)?.pop() else {
        return Ok(());
    };
    let mut card = build_task_card(db, &app.state::<AppState>(), execution)?;
    task_card_updates::record(db, &mut card, now_millis()? as i64)?;
    emit(
        app,
        VokiaEvent::TaskCardUpdated {
            project_id,
            item_id: root.to_string(),
            card: Box::new(card),
        },
    )
}

fn in_execution(at: i64, execution: &TaskExecution) -> bool {
    at >= execution.started_at && execution.ended_at.is_none_or(|end| at <= end)
}

fn milestones_of(cards: &[&BacklogItem], execution: &TaskExecution) -> Vec<TaskCardMilestone> {
    let mut milestones: Vec<TaskCardMilestone> = cards
        .iter()
        .flat_map(|card| {
            card.activity.iter().filter_map(|entry| {
                let at = parse_activity_timestamp_ms(&entry.at)?;
                in_execution(at, execution).then(|| TaskCardMilestone {
                    item_id: card.id.clone(),
                    text: entry.text.clone(),
                    at,
                })
            })
        })
        .collect();
    milestones.sort_by_key(|milestone| milestone.at);
    milestones
}

struct LiveWork {
    active: Vec<TaskCardAgent>,
    queued: bool,
}

fn live_work(state: &AppState, project_id: i64, items: &HashSet<String>) -> LiveWork {
    let Ok(flow) = state.flow.lock() else {
        return LiveWork { active: Vec::new(), queued: false };
    };
    let mut active: Vec<TaskCardAgent> = flow
        .running
        .iter()
        .filter(|(key, item)| key.project_id == project_id && items.contains(*item))
        .map(|(key, item)| TaskCardAgent {
            agent: key.agent.clone(),
            item_id: item.clone(),
            state: flow
                .agent_states
                .get(&(project_id, key.agent.clone()))
                .copied()
                .unwrap_or(AgentState::Thinking),
        })
        .collect();
    active.sort_by(|a, b| a.agent.as_str().cmp(b.agent.as_str()));
    let waiting = flow.waiting.get(&project_id).is_some_and(|queue| {
        queue
            .iter()
            .any(|entry| entry.context.item_id.as_ref().is_some_and(|item| items.contains(item)))
    });
    let pending = flow.pending.iter().any(|(key, jobs)| {
        key.project_id == project_id
            && jobs
                .iter()
                .any(|job| job.context.item_id.as_ref().is_some_and(|item| items.contains(item)))
    });
    LiveWork { active, queued: waiting || pending }
}

fn phase_of(
    execution: &TaskExecution,
    column: Option<&str>,
    decisions: &[StoredDecision],
    live: &LiveWork,
) -> TaskPhase {
    match execution.outcome.as_deref() {
        Some(OUTCOME_DONE) => return TaskPhase::Concluida,
        Some(OUTCOME_FAILED) => return TaskPhase::Falhou,
        Some(_) => return TaskPhase::Parada,
        None => {}
    }
    if decisions.iter().any(|decision| decision.resolved_at.is_none()) {
        return TaskPhase::AguardandoVoce;
    }
    if execution.pause_requested {
        return if live.active.is_empty() { TaskPhase::Pausada } else { TaskPhase::Pausando };
    }
    if !live.active.is_empty() {
        return TaskPhase::Executando;
    }
    if column == Some(IN_REVIEW_COLUMN) {
        return TaskPhase::Revisao;
    }
    if live.queued {
        return TaskPhase::Fila;
    }
    TaskPhase::Executando
}

pub(crate) fn build_task_card(
    db: &Db,
    state: &AppState,
    execution: TaskExecution,
) -> Result<TaskCardSnapshot, FlowError> {
    let project_id = execution.project_id;
    let card = db.read_card(project_id, &execution.item_id)?;
    let stage_cards = db.plan_stages(project_id, &card.id)?;
    let mut stages = Vec::with_capacity(stage_cards.len());
    for stage in &stage_cards {
        stages.push(TaskCardStage {
            id: stage.id.clone(),
            title: stage.title.clone(),
            who: stage.who.clone(),
            column: stage.column.clone(),
            state: db.task_stage(project_id, &stage.id)?.map(|row| row.state),
            review_gate: stage.review_gate,
        });
    }
    let items: HashSet<String> = std::iter::once(card.id.clone())
        .chain(stage_cards.iter().map(|stage| stage.id.clone()))
        .collect();
    let item_list: Vec<String> = items.iter().cloned().collect();
    let decisions = db.item_decisions_since(project_id, &item_list, execution.started_at)?;
    let live = live_work(state, project_id, &items);
    let phase = phase_of(&execution, card.column.as_deref(), &decisions, &live);
    let cards: Vec<&BacklogItem> = std::iter::once(&card).chain(stage_cards.iter()).collect();
    let milestones = milestones_of(&cards, &execution);
    let artifacts = db.item_artifacts(project_id, &card.id, Some(execution.id))?;
    // Card com plano costuma não ter critérios próprios: os do plano (um por etapa) contam no lugar.
    let criteria: Vec<bool> = if card.criteria.is_empty() {
        db.plan_criteria(project_id, &card.id)?.iter().map(|criterion| criterion.done).collect()
    } else {
        card.criteria.iter().map(|criterion| criterion.done).collect()
    };
    let mut snapshot = TaskCardSnapshot {
        face: TaskCardFace {
            phase,
            title: card.title.clone(),
            criteria_done: criteria.iter().filter(|done| **done).count(),
            criteria_total: criteria.len(),
            criteria: card.criteria.clone(),
            stages,
        },
        column: card.column.clone(),
        active: live.active,
        decisions,
        artifacts,
        milestones,
        updates: Vec::new(),
        execution,
    };
    snapshot.updates = task_card_updates::updates_of(db, &card, &snapshot)?;
    Ok(snapshot)
}

pub(crate) fn is_item_paused(app: &AppHandle, project_id: i64, item_id: Option<&str>) -> bool {
    let Some(item_id) = item_id else {
        return false;
    };
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return false;
    };
    let root = execution_root(db, project_id, item_id);
    db.is_execution_paused(project_id, &root).unwrap_or(false)
}

// Segura o pedido automático do card pausado; devolve false quando o card não está pausado e o pedido deve seguir.
pub(crate) fn hold_if_paused(
    app: &AppHandle,
    project_id: i64,
    from: Speaker,
    recipient: Agent,
    text: &str,
    context: &RequestContext,
) -> bool {
    let Some(item_id) = context.item_id.as_deref() else {
        return false;
    };
    if !is_item_paused(app, project_id, Some(item_id)) {
        return false;
    }
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return false;
    };
    let root_item = execution_root(db, project_id, item_id);
    let state = app.state::<AppState>();
    let Ok(mut paused) = state.task_cards.paused.lock() else {
        return false;
    };
    paused.push(PausedRequest {
        project_id,
        root_item: root_item.clone(),
        from,
        recipient,
        text: text.to_string(),
        context: context.clone(),
    });
    drop(paused);
    schedule_publish(app, project_id, &root_item);
    true
}

pub(crate) fn pause(app: &AppHandle, project_id: i64, item_id: &str) -> Result<TaskExecution, FlowError> {
    let db_state = app.state::<DbState>();
    let db = db_state.require()?;
    let root = execution_root(db, project_id, item_id);
    let execution = db.set_execution_pause(project_id, &root, true)?;
    schedule_publish(app, project_id, &root);
    Ok(execution)
}

// Retoma: as delegações seguras voltam pela fila de espera e os pedidos automáticos seguros são reenviados.
pub(crate) fn resume(app: &AppHandle, project_id: i64, item_id: &str) -> Result<TaskExecution, FlowError> {
    let db_state = app.state::<DbState>();
    let db = db_state.require()?;
    let root = execution_root(db, project_id, item_id);
    let execution = db.set_execution_pause(project_id, &root, false)?;
    let state = app.state::<AppState>();
    let held: Vec<PausedRequest> = {
        let mut paused = state.task_cards.paused.lock().map_err(|_| FlowError::QueuePoisoned)?;
        let (held, kept) = std::mem::take(&mut *paused)
            .into_iter()
            .partition(|request| request.project_id == project_id && request.root_item == root);
        *paused = kept;
        held
    };
    for request in held {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            let _ = super::flow::handle_request_from(
                &app,
                &state,
                &request.text,
                request.from,
                request.recipient,
                request.project_id,
                request.context,
            )
            .await;
        });
    }
    super::flow::drain_waiting_for_project(app, &state, project_id);
    schedule_publish(app, project_id, &root);
    Ok(execution)
}

// Card parado pelo usuário: o que estava segurado pela pausa não volta mais.
// Os pedidos segurados ficam no card raiz da execução: uma etapa de plano parada libera os do plano inteiro.
pub(crate) fn forget_paused(app: &AppHandle, state: &AppState, project_id: i64, item_id: &str) {
    let root = app
        .state::<DbState>()
        .db()
        .map_or_else(|| item_id.to_string(), |db| execution_root(db, project_id, item_id));
    if let Ok(mut paused) = state.task_cards.paused.lock() {
        paused.retain(|request| !(request.project_id == project_id && request.root_item == root));
    }
}

pub(crate) fn paused_requests(state: &AppState) -> Vec<PausedRequest> {
    state
        .task_cards
        .paused
        .lock()
        .map(|paused| paused.clone())
        .unwrap_or_default()
}

pub(crate) fn restore_paused_requests(state: &AppState, requests: Vec<PausedRequest>) {
    if let Ok(mut paused) = state.task_cards.paused.lock() {
        paused.extend(requests);
    }
}

pub(crate) fn forget_project(state: &AppState, project_id: i64) {
    if let Ok(mut paused) = state.task_cards.paused.lock() {
        paused.retain(|request| request.project_id != project_id);
    }
}

// Card raiz do turno em andamento do agente: é nele que um artefato criado agora é registrado.
pub(crate) fn running_root_item(app: &AppHandle, project_id: i64, agent: &Agent) -> Option<String> {
    let state = app.try_state::<AppState>()?;
    let item = state
        .flow
        .lock()
        .ok()?
        .running
        .get(&SessionKey { project_id, agent: agent.clone() })
        .cloned()?;
    let db_state = app.state::<DbState>();
    let db = db_state.db()?;
    Some(execution_root(db, project_id, &item))
}

#[cfg(test)]
#[path = "../../tests/task_card_tests.rs"]
mod tests;
