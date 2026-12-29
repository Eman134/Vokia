use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use tokio::time::MissedTickBehavior;

use crate::agents::Agent;
use crate::agents::AgentRegistry;
use crate::db::{DbState, OrchestrationSnapshot};
use crate::diagnostics::{guard_step, guard_task};
use crate::events::{AgentState, Speaker, VokiaEvent};
use crate::orchestration::stages::{self, StallAction};
use crate::projects::worktree;
use crate::session_key::SessionKey;
use crate::state::{
    ActiveDelegation, AppState, FlowQueue, RequestContext, MAX_WATCHDOG_RETRIES,
    MIN_DELEGATION_PING_SECS,
};

use super::super::emit::{emit, emit_artifacts_changed, emit_backlog_changed};
use super::super::error::{FlowError, RequestOutcome};
use super::super::memory_review;
use super::super::runs::is_agent_paused;
use super::super::task_card;
use crate::i18n::{format, locale_from_app};
use super::super::project_context::load_project;
use super::batch::{
    base_agent, close_branch, finish_item, flush_card_settlements_if_settled,
    has_open_decision_for, mark_deferred_failed, resolve_card_leader,
    wake_leader_for_interruption,
};
use super::waiting::drain_waiting;
use super::{handle_request, load_orchestration};

pub(crate) fn spawn_delegation_watchdog(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(MIN_DELEGATION_PING_SECS));
        // Depois de o computador dormir, uma varredura basta: as perdidas não precisam rodar em rajada.
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            guard_step("delegation_watchdog", || sweep_silent_delegations(&app));
            guard_step("stage_watchdog", || sweep_stalled_stages(&app));
        }
    });
}

// Task parada: a etapa ficou sem movimento além do intervalo de ping, sem delegação pendente nem fluxo rodando no projeto.
// Reenvia ao nó da etapa enquanto houver tentativas; esgotadas, sobe ao líder do flow desse nó.
// Bem acima do ping de delegação: cada reenvio reabre o contexto inteiro do agente, então só vale para etapa parada de fato.
const STALL_AFTER_SECS: i64 = 180;
const STALL_AFTER_MS: i64 = STALL_AFTER_SECS * 1000;
const MAX_STAGE_RESENDS: i64 = MAX_WATCHDOG_RETRIES as i64;
const STALL_RESEND_TEXT: &str = "orchestrator.stall.resend";
const STALL_ESCALATE_TEXT: &str = "orchestrator.stall.escalate";
const STALL_NO_LEADER_TEXT: &str = "orchestrator.stall.noLeader";
const COLUMN_IN_PROGRESS: &str = "In progress";

pub(super) fn sweep_stalled_stages(app: &AppHandle) {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    let Ok(stalled) = db.stalled_task_stages(STALL_AFTER_MS) else {
        return;
    };
    let state = app.state::<AppState>();
    let locale = locale_from_app(app);
    for stage in stalled {
        let Some(agent) = Agent::from_stored(&stage.agent) else {
            continue;
        };
        if stage_is_moving(&state, stage.project_id, &stage.item_id, &agent) {
            continue;
        }
        let item = stage.item_id.as_str();
        if has_open_decision_for(&state, stage.project_id, &agent, Some(item)) {
            continue;
        }
        if held_by_user(app, db, stage.project_id, &agent, item) {
            continue;
        }
        match stages::stall_action(stage.retries, MAX_STAGE_RESENDS) {
            StallAction::Resend => {
                if db.bump_task_stage_retry(stage.project_id, item).is_err() {
                    continue;
                }
                let text = format(locale, STALL_RESEND_TEXT, &[("item", item)]);
                spawn_silent_stage_request(app, stage.project_id, item, agent, &text);
                let _ = emit_stage(app, stage.project_id, item);
            }
            StallAction::Escalate => {
                if set_stage_state(app, stage.project_id, item, stages::STAGE_ESCALATED).is_err() {
                    continue;
                }
                let leader = load_orchestration(app)
                    .ok()
                    .flatten()
                    .and_then(|snapshot| stage_leader(&snapshot, &agent))
                    .or_else(|| {
                        app.state::<AgentRegistry>()
                            .team()
                            .ok()
                            .map(|team| resolve_card_leader(app, &team, stage.project_id, item, None))
                    });
                match leader {
                    Some(leader)
                        if leader != agent
                            && !has_open_decision_for(&state, stage.project_id, &leader, Some(item)) =>
                    {
                        let text = format(
                            locale,
                            STALL_ESCALATE_TEXT,
                            &[
                                ("item", item),
                                ("agent", agent.as_str()),
                                ("retries", &stage.retries.to_string()),
                            ],
                        );
                        spawn_silent_stage_request(app, stage.project_id, item, leader, &text);
                    }
                    _ => {
                        let message = format(
                            locale,
                            STALL_NO_LEADER_TEXT,
                            &[("item", item), ("agent", agent.as_str())],
                        );
                        record_on_card(app, stage.project_id, item, &message);
                        let _ = emit(app, VokiaEvent::Error { message });
                    }
                }
            }
        }
    }
}

// Parada pedida pelo usuário (agente ou task pausada, card fora de execução) não é etapa travada: não gasta tentativa.
pub(super) fn held_by_user(app: &AppHandle, db: &crate::db::Db, project_id: i64, agent: &Agent, item_id: &str) -> bool {
    if is_agent_paused(app, project_id, agent) || task_card::is_item_paused(app, project_id, Some(item_id)) {
        return true;
    }
    let root = task_card::execution_root(db, project_id, item_id);
    !db.read_card(project_id, &root)
        .is_ok_and(|card| card.column.as_deref() == Some(COLUMN_IN_PROGRESS))
}

// Líder do flow em que o agente está posicionado.
fn stage_leader(snapshot: &OrchestrationSnapshot, agent: &Agent) -> Option<Agent> {
    let placement = snapshot
        .placements
        .iter()
        .find(|placement| placement.agent_id == agent.as_str())?;
    let team = snapshot
        .teams
        .iter()
        .find(|team| team.id == placement.team_id)?;
    Agent::from_stored(team.leader_agent.as_deref()?)
}

// Só o próprio card, o agente da etapa (ou réplica dele) e as delegações do card seguram a etapa: outra task
// rodando no mesmo projeto não pode impedir que a parada seja vista.
pub(super) fn stage_is_moving(state: &AppState, project_id: i64, item_id: &str, agent: &Agent) -> bool {
    if has_pending_delegation(state, project_id, item_id) {
        return true;
    }
    let Ok(flow) = state.flow.lock() else {
        return true;
    };
    let base = base_agent(agent);
    let item_running = flow
        .running
        .iter()
        .any(|(key, running)| key.project_id == project_id && running == item_id);
    let agent_busy = flow
        .pending
        .keys()
        .any(|key| key.project_id == project_id && base_agent(&key.agent) == base);
    item_running || agent_busy
}

fn has_pending_delegation(state: &AppState, project_id: i64, item_id: &str) -> bool {
    let Ok(flow) = state.flow.lock() else {
        return true;
    };
    let active = flow.active_delegations.values().any(|delegation| {
        delegation.project_id == project_id
            && delegation.item_id.as_deref() == Some(item_id)
            && (!delegation.activated || delegation_is_running(&flow, delegation))
    });
    let waiting = flow.waiting.get(&project_id).is_some_and(|queue| {
        queue
            .iter()
            .any(|entry| entry.context.item_id.as_deref() == Some(item_id))
    });
    active || waiting
}

fn delegation_is_running(flow: &FlowQueue, delegation: &ActiveDelegation) -> bool {
    let session_key = SessionKey {
        project_id: delegation.project_id,
        agent: delegation.to_agent.clone(),
    };
    let has_session =
        flow.running.contains_key(&session_key) || flow.pending.contains_key(&session_key);
    let agent_state = flow
        .agent_states
        .get(&(delegation.project_id, delegation.to_agent.clone()))
        .copied();
    has_session && agent_state != Some(AgentState::Idle)
}

// Pedido de retomada ao agente (ou ao líder): entra pelo mesmo caminho de um pedido novo, preso ao card.
pub(in crate::orchestrator) fn spawn_stage_request(app: &AppHandle, project_id: i64, item_id: &str, recipient: Agent, text: &str) {
    spawn_stage_request_inner(app, project_id, item_id, recipient, text, false);
}

fn spawn_silent_stage_request(app: &AppHandle, project_id: i64, item_id: &str, recipient: Agent, text: &str) {
    spawn_stage_request_inner(app, project_id, item_id, recipient, text, true);
}

fn spawn_stage_request_inner(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    recipient: Agent,
    text: &str,
    silent: bool,
) {
    let app = app.clone();
    let text = text.to_string();
    let item_id = item_id.to_string();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let mut context = RequestContext::new(None, Some(item_id), None);
        context.silent = silent;
        if super::super::task_card::hold_if_paused(&app, project_id, Speaker::User, recipient.clone(), &text, &context) {
            return;
        }
        let _ = handle_request(&app, &state, &text, recipient, project_id, context).await;
    });
}

// Card que foi para Done: limpa o worktree e a branch dele em segundo plano. Falha ou motivo de manter viram
// registro na atividade do card; a conclusão do card não espera nem depende disso.
pub(crate) fn schedule_done_cleanup(app: &AppHandle, project_id: i64, item_id: &str) {
    crate::commands::issue_sync::schedule_issue_close(app, project_id, item_id);
    memory_review::schedule_memory_review(
        app,
        project_id,
        memory_review::ReviewTrigger::CardDone,
        None,
        Some(item_id.to_string()),
        None,
    );
    let app = app.clone();
    let item = item_id.to_string();
    tauri::async_runtime::spawn(async move {
        let outcome = done_cleanup(&app, project_id, &item).await;
        let locale = locale_from_app(&app);
        let text = match outcome {
            Ok(worktree::CleanupOutcome::Absent) => return,
            Ok(worktree::CleanupOutcome::Removed) => format(locale, "cardWorkspace.cleanup.removed", &[("item", &item)]),
            Ok(worktree::CleanupOutcome::Kept(reason)) => format(
                locale,
                "cardWorkspace.cleanup.kept",
                &[("item", &item), ("reason", &reason.localized(locale))],
            ),
            Err(error) => format(
                locale,
                "cardWorkspace.cleanup.failed",
                &[("item", &item), ("error", &error.to_string())],
            ),
        };
        record_on_card(&app, project_id, &item, &text);
    });
}

// Registro no card que precisa sobreviver ao app fechado; card inexistente ou sem banco não vira erro de quem chama.
pub(in crate::orchestrator) fn record_on_card(app: &AppHandle, project_id: i64, item_id: &str, text: &str) {
    let state = app.state::<DbState>();
    let Some(db) = state.db() else {
        return;
    };
    if db.add_card_activity(project_id, item_id, text).is_ok() {
        let _ = emit_backlog_changed(app, project_id);
    }
}

async fn done_cleanup(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
) -> Result<worktree::CleanupOutcome, FlowError> {
    let refinery = app.state::<AppState>().sessions.refinery_lock(project_id);
    let _refinery_guard = refinery.lock_owned().await;
    let project = load_project(app, project_id)?;
    let root = worktree::project_worktrees_dir(
        &app.path().app_data_dir().map_err(FlowError::ArchivePath)?,
        project_id,
    );
    let worktree_path = worktree::worktree_path_for(&root, item_id);
    app.state::<AppState>()
        .sessions
        .release_worktree(project_id, item_id, Some(&worktree_path))
        .await;
    let (outcome, teardown_warning) = worktree::cleanup_done_with_teardown(
        Path::new(&project.path),
        &root,
        item_id,
        project.teardown_command.as_deref(),
    )
    .await
    .map_err(FlowError::Worktree)?;
    if let Some(warning) = teardown_warning {
        if let Ok(db) = app.state::<DbState>().require() {
            let _ = db.add_card_activity(project_id, item_id, &warning);
        }
    }
    if matches!(
        outcome,
        worktree::CleanupOutcome::Removed | worktree::CleanupOutcome::Absent
    ) {
        if let Some(db) = app.state::<DbState>().db() {
            if db.set_item_worktree(project_id, item_id, None, None).is_ok() {
                let _ = emit_backlog_changed(app, project_id);
            }
        }
    }
    Ok(outcome)
}

const DEAD_WORKTREE_SWEEP_INTERVAL: std::time::Duration = std::time::Duration::from_secs(300);
const DEAD_WORKTREE_INITIAL_DELAY: std::time::Duration = std::time::Duration::from_secs(10);

// Varredura periódica de worktrees mortos (concluídos, arquivados ou órfãos) em todos os projetos.
pub(crate) fn spawn_dead_worktree_sweeper(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(DEAD_WORKTREE_INITIAL_DELAY).await;
        let mut interval = tokio::time::interval(DEAD_WORKTREE_SWEEP_INTERVAL);
        loop {
            interval.tick().await;
            let sweeper = app.clone();
            guard_task("worktree_sweeper", async move { sweep_all_projects(&sweeper).await }).await;
        }
    });
}

async fn sweep_all_projects(app: &AppHandle) {
    let Ok(data_dir) = app.path().app_data_dir() else {
        return;
    };
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    let Ok(projects) = db.list_projects() else {
        return;
    };
    for project in projects {
        let Ok(active_ids) = db.open_card_ids(project.id) else {
            continue;
        };
        let root = worktree::project_worktrees_dir(&data_dir, project.id);
        let _ = worktree::sweep_dead_worktrees(Path::new(&project.path), &root, &active_ids).await;
    }
}

// Leva a etapa atual da task à tela e aos eventos; sem banco, a etapa simplesmente não sai.
pub(crate) fn emit_stage(app: &AppHandle, project_id: i64, item_id: &str) -> Result<(), FlowError> {
    let state = app.state::<DbState>();
    let Some(db) = state.db() else {
        return Ok(());
    };
    match db.task_stage(project_id, item_id) {
        Ok(Some(stage)) => emit(app, VokiaEvent::TaskStage { stage }),
        _ => Ok(()),
    }
}

// Único caminho para mudar a etapa de uma task: o banco grava etapa, card filho, pai e artefato numa transação;
// aqui a tela recebe a etapa, o quadro e os artefatos já atualizados.
pub(crate) fn set_stage_state(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    stage_state: &str,
) -> Result<(), FlowError> {
    app.state::<DbState>()
        .require()?
        .set_task_stage_state(project_id, item_id, stage_state)?;
    publish_stage(app, project_id, item_id)
}

// Etapa gravada que mudou: a task, o quadro e os artefatos são avisados juntos.
pub(crate) fn publish_stage(app: &AppHandle, project_id: i64, item_id: &str) -> Result<(), FlowError> {
    emit_stage(app, project_id, item_id)?;
    emit_backlog_changed(app, project_id)?;
    emit_artifacts_changed(app, project_id)
}

// Etapa mudada pelo quadro ou pelo critério: o quadro já foi avisado por quem gravou. Sem a linha da task
// (etapa devolvida ao Backlog), não há etapa a enviar e a tela recarrega o fluxo inteiro.
pub(crate) fn publish_plan_stage_change(app: &AppHandle, project_id: i64, stage_id: &str) -> Result<(), FlowError> {
    let db_state = app.state::<DbState>();
    let stage = match db_state.db() {
        Some(db) => db.task_stage(project_id, stage_id)?,
        None => None,
    };
    match stage {
        Some(stage) => emit(app, VokiaEvent::TaskStage { stage })?,
        None => emit(app, VokiaEvent::OrchestrationChanged)?,
    }
    emit_artifacts_changed(app, project_id)
}

// Delegação ativada só sai quando o ramo já foi encerrado; enquanto aberto, segue monitorada para detectar
// interrupções ou travamentos e reenviar ou escalar ao líder em tempo hábil.
pub(super) fn sweep_silent_delegations(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (retry_projects, gave_up) = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        let FlowQueue {
            active_delegations,
            open_branches,
            batches,
            running,
            pending,
            agent_states,
            ..
        } = &mut *flow;
        let branch_is_open = |delegation: &ActiveDelegation| {
            let session_key = SessionKey {
                project_id: delegation.project_id,
                agent: delegation.to_agent.clone(),
            };
            let has_open_branch = delegation.item_id.as_ref().is_some_and(|item| {
                open_branches
                    .get(&(delegation.project_id, item.clone()))
                    .is_some_and(|count| *count > 0)
            });
            let has_open_batch = delegation
                .batch
                .is_some_and(|batch_id| batches.contains_key(&batch_id));
            let has_session = running.contains_key(&session_key) || pending.contains_key(&session_key);
            has_open_branch || has_open_batch || has_session
        };
        active_delegations.retain(|_, delegation| !delegation.activated || branch_is_open(delegation));
        let mut retry_projects = HashSet::new();
        let mut gave_up = Vec::new();
        for (key, delegation) in active_delegations.iter_mut() {
            if delegation.activated {
                let session_key = SessionKey {
                    project_id: delegation.project_id,
                    agent: delegation.to_agent.clone(),
                };
                let has_session =
                    running.contains_key(&session_key) || pending.contains_key(&session_key);
                let agent_state = agent_states
                    .get(&(delegation.project_id, delegation.to_agent.clone()))
                    .copied();
                if has_session && agent_state != Some(AgentState::Idle) {
                    delegation.created_at = Instant::now();
                    continue;
                }
            }
            if delegation.created_at.elapsed() < delegation.ping_interval {
                continue;
            }
            if delegation.retries < MAX_WATCHDOG_RETRIES {
                delegation.retries += 1;
                delegation.created_at = Instant::now();
                retry_projects.insert(delegation.project_id);
            } else {
                gave_up.push(key.clone());
            }
        }
        let gave_up: Vec<ActiveDelegation> = gave_up
            .iter()
            .filter_map(|key| active_delegations.remove(key))
            .collect();
        (retry_projects, gave_up)
    };
    for project_id in retry_projects {
        drain_waiting(app, &state, project_id);
    }
    let locale = locale_from_app(app);
    for delegation in gave_up {
        let agent = delegation.to_agent.as_str();
        let message = match (delegation.activated, delegation.item_id.as_deref()) {
            (true, Some(item)) => format(
                locale,
                "orchestrator.delegationInterruptedCard",
                &[("agent", agent), ("item", item)],
            ),
            (true, None) => format(locale, "orchestrator.delegationInterrupted", &[("agent", agent)]),
            (false, Some(item)) => format(
                locale,
                "orchestrator.delegationNoReplyCard",
                &[("agent", agent), ("item", item)],
            ),
            (false, None) => format(locale, "orchestrator.delegationNoReply", &[("agent", agent)]),
        };
        if let Some(item) = &delegation.item_id {
            record_on_card(app, delegation.project_id, item, &message);
        }
        if let (Some(batch), Ok(team)) = (delegation.batch, app.state::<AgentRegistry>().team()) {
            mark_deferred_failed(
                &state,
                delegation.project_id,
                delegation.item_id.as_deref(),
                Some(batch),
            );
            finish_item(
                app,
                &state,
                &team,
                Some(batch),
                &delegation.to_agent,
                message.clone(),
                None,
                None,
            );
            if let Some(item) = &delegation.item_id {
                close_branch(&state, delegation.project_id, item, true);
                flush_card_settlements_if_settled(
                    app,
                    &state,
                    delegation.project_id,
                    item,
                    Some(RequestOutcome::Failed),
                );
            }
        } else if let Some(item) = &delegation.item_id {
            close_branch(&state, delegation.project_id, item, true);
            flush_card_settlements_if_settled(
                app,
                &state,
                delegation.project_id,
                item,
                Some(RequestOutcome::Failed),
            );
            wake_leader_for_interruption(
                app,
                &state,
                delegation.project_id,
                item,
                &delegation.to_agent,
                &message,
            );
        }
        let _ = emit(app, VokiaEvent::Error { message });
    }
}

