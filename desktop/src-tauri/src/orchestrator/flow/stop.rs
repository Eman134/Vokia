use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::DbState;
use crate::events::{AgentState, Speaker};
use crate::i18n::locale_from_app;
use crate::session_key::SessionKey;
use crate::state::{AppState, DeferredSettlement};

use super::super::emit::{emit_backlog_changed, emit_feed_note_scoped, emit_state, now_millis, reconcile_waiting};
use super::super::ephemeral_progress::publish_unfinished_turn;
use super::super::error::{FlowError, RequestOutcome};
use super::super::{decision_store, task_card};
use super::batch::{
    close_branch, emit_settlements, flush_card_settlements_if_settled, flush_orphaned_batch_settlements,
    mark_deferred_failed, seal_batch, settle_or_defer_runs, upsert_deferred,
};
use super::card_sweep::CardSweep;
use super::waiter_sweep::WaiterSweep;
use super::waiting::drain_waiting;

const READY_COLUMN: &str = "Ready";
const IN_PROGRESS_COLUMN: &str = "In progress";

fn remove_flow_jobs(app: &AppHandle, ids: Vec<i64>) {
    if ids.is_empty() {
        return;
    }
    if let Some(db) = app.state::<DbState>().db() {
        for id in ids {
            let _ = db.remove_flow_job(id);
        }
    }
}

// Quando um card vai para revisão ou é concluído, avisos internos antigos de delegação na fila não devem
// acordar o líder de novo em turnos redundantes; pedidos escritos pelo usuário permanecem intactos.
pub(crate) fn clear_obsolete_card_wakes(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: &str,
) {
    let mut removed_db_ids = Vec::new();
    let mut settlements = Vec::new();
    if let Ok(mut flow) = state.flow.lock() {
        flow.take_deferred_wakes(|pid, wake| {
            pid == project_id && !wake.feedback && wake.item_id.as_deref() == Some(item_id)
        });
        let (removed_held, kept_held): (Vec<_>, Vec<_>) = std::mem::take(&mut flow.held_requests)
            .into_iter()
            .partition(|request| {
                request.project_id == project_id
                    && request.context.item_id.as_deref() == Some(item_id)
                    && request.context.silent
                    && !request.context.user_authored
                    && !request.context.feedback
            });
        flow.held_requests = kept_held;
        for request in removed_held {
            if let Some(run_id) = request.context.run_id {
                upsert_deferred(
                    &mut settlements,
                    DeferredSettlement {
                        run_id,
                        project_id,
                        outcome: RequestOutcome::Finished,
                    },
                );
            }
        }
        for (key, deque) in flow.pending.iter_mut() {
            if key.project_id != project_id {
                continue;
            }
            let (removed, kept) = std::mem::take(deque).into_iter().partition::<Vec<_>, _>(|job| {
                job.context.item_id.as_deref() == Some(item_id)
                    && job.context.silent
                    && !job.context.user_authored
                    && !job.context.feedback
            });
            *deque = kept.into_iter().collect();
            for job in removed {
                removed_db_ids.extend(job.db_id);
                if let Some(run_id) = job.context.run_id {
                    upsert_deferred(
                        &mut settlements,
                        DeferredSettlement {
                            run_id,
                            project_id,
                            outcome: RequestOutcome::Finished,
                        },
                    );
                }
            }
        }
    }
    remove_flow_jobs(app, removed_db_ids);
    let _ = emit_settlements(app, settlements);
}

pub(super) fn abandon_pre_flow(
    app: &AppHandle,
    state: &AppState,
    key: &SessionKey,
    item_id: Option<&str>,
    batch_id: Option<u64>,
    run_id: Option<u64>,
) {
    if let Some(id) = run_id {
        let _ = settle_or_defer_runs(
            app,
            state,
            key.project_id,
            &key.agent,
            item_id,
            batch_id,
            &[id],
            RequestOutcome::Failed,
        );
    }
    if let Some(batch) = batch_id {
        mark_deferred_failed(state, key.project_id, item_id, Some(batch));
        seal_batch(app, state, batch);
    }
    abandon_flow(app, state, key, item_id);
}

// O fluxo não chegou a rodar: solta a reserva da sessão e o ramo do card, para não prender open_branches nem pending.
pub(super) fn abandon_flow(app: &AppHandle, state: &AppState, key: &SessionKey, item_id: Option<&str>) {
    let mut queued_settlements = Vec::new();
    let mut dropped_branches = Vec::new();
    let mut dropped_batches = Vec::new();
    if let Ok(mut flow) = state.flow.lock() {
        for job in flow.pending.remove(key).into_iter().flatten() {
            if let Some(run_id) = job.context.run_id {
                upsert_deferred(&mut queued_settlements, DeferredSettlement::failed(run_id, key.project_id));
            }
            if let Some(item) = job.context.item_id {
                dropped_branches.push(item);
            }
            if let Some(batch) = job.context.batch {
                dropped_batches.push(batch);
            }
        }
        flow.running.remove(key);
        flow.active_delegations
            .remove(&(key.project_id, key.agent.clone(), item_id.map(str::to_string)));
    }
    if let Some(db) = app.state::<DbState>().db() {
        let _ = db.clear_flow_queue_for_session(key.project_id, &key.agent);
    }
    for batch in dropped_batches {
        mark_deferred_failed(state, key.project_id, None, Some(batch));
        seal_batch(app, state, batch);
    }
    for dropped_item in dropped_branches {
        close_branch(state, key.project_id, &dropped_item, true);
        flush_card_settlements_if_settled(app, state, key.project_id, &dropped_item, Some(RequestOutcome::Failed));
    }
    match item_id {
        Some(item) => {
            close_branch(state, key.project_id, item, true);
            flush_card_settlements_if_settled(app, state, key.project_id, item, Some(RequestOutcome::Failed));
        }
        None => flush_orphaned_batch_settlements(app, state, key.project_id, Some(RequestOutcome::Failed)),
    }
    let _ = emit_settlements(app, queued_settlements);
    reconcile_waiting(app, state, key.project_id);
    drain_waiting(app, state, key.project_id);
}

/// Interrompe qualquer execução, fila ou delegação ativa de um card e o devolve para Ready se estava em andamento.
pub(crate) async fn stop_task_flow(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: &str,
) -> Result<bool, FlowError> {
    let (active_keys, had_pending) = match state.flow.lock() {
        Ok(mut flow) => {
            let sweep = CardSweep::run(&mut flow, project_id, item_id);
            drop(flow);
            let _ = emit_settlements(app, sweep.settlements);
            remove_flow_jobs(app, sweep.removed_db_ids);
            (sweep.active_keys, sweep.had_pending)
        }
        Err(_) => (Vec::new(), false),
    };
    for key in &active_keys {
        state.continuations.cancel_agent(project_id, &key.agent);
        interrupt_keeping_segment(app, state, key).await;
        let _ = emit_state(app, project_id, key.agent.clone(), AgentState::Idle, Some(item_id));
    }
    if let Ok(mut decisions) = state.decisions.lock() {
        decisions.retain(|_, d| !(d.project_id == project_id && d.item_id.as_deref() == Some(item_id)));
    }
    let _ = decision_store::dismiss_item(app, project_id, item_id);
    crate::shell::sync_user_attention(app, false);
    task_card::forget_paused(app, state, project_id, item_id);
    return_card_to_ready(app, project_id, item_id);
    reconcile_waiting(app, state, project_id);
    drain_waiting(app, state, project_id);
    Ok(!active_keys.is_empty() || had_pending)
}

// advance_card só leva para In progress/In review: a volta para Ready é o movimento do quadro.
fn return_card_to_ready(app: &AppHandle, project_id: i64, item_id: &str) {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    let in_progress = db
        .read_card(project_id, item_id)
        .is_ok_and(|card| card.column.as_deref() == Some(IN_PROGRESS_COLUMN));
    if in_progress && db.move_backlog_item(project_id, item_id, READY_COLUMN).is_ok() {
        let _ = db.add_card_activity(
            project_id,
            item_id,
            crate::i18n::text(locale_from_app(app), "orchestrator.cardStoppedActivity"),
        );
        let _ = emit_backlog_changed(app, project_id);
    }
}

/// Interrompe imediatamente o turno atual de um agente (sem pausá-lo globalmente),
/// encerra também quem estava esperando por ele (em cadeia) e registra "Parado" na conversa.
pub(crate) async fn stop_agent_turn(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    agent: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> Result<bool, FlowError> {
    let waiters = collect_and_clear_waiters(app, state, project_id, agent, item_id);
    let mut any_interrupted = stop_single_agent_turn(app, state, project_id, agent, item_id, channel_id).await?;
    for (waiter, waiter_item) in waiters {
        let waiter_item = waiter_item.as_deref().or(item_id);
        any_interrupted |= stop_single_agent_turn(app, state, project_id, &waiter, waiter_item, channel_id).await?;
    }
    reconcile_waiting(app, state, project_id);
    drain_waiting(app, state, project_id);
    Ok(any_interrupted)
}

fn collect_and_clear_waiters(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    root_agent: &Agent,
    item_id: Option<&str>,
) -> Vec<(Agent, Option<String>)> {
    let Some(sweep) = state
        .flow
        .lock()
        .ok()
        .map(|mut flow| WaiterSweep::run(&mut flow, project_id, root_agent, item_id))
    else {
        return Vec::new();
    };
    remove_flow_jobs(app, sweep.removed_db_ids);
    let _ = emit_settlements(app, sweep.settlements);
    sweep.waiters
}

// Interrompe o turno e deixa na conversa o que o agente já tinha escrito.
async fn interrupt_keeping_segment(app: &AppHandle, state: &AppState, key: &SessionKey) -> bool {
    // Capturados antes de interromper: o turno sai do registro assim que morre.
    let live = state.steering.team_segments(key.project_id, &key.agent);
    let interrupted = state.sessions.interrupt_turn(key).await.unwrap_or(false);
    if let Some(db) = app.state::<DbState>().db() {
        for segment in &live {
            publish_unfinished_turn(app, db, segment);
        }
    }
    interrupted
}

async fn stop_single_agent_turn(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    agent: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> Result<bool, FlowError> {
    state.continuations.cancel_agent(project_id, agent);
    let key = SessionKey {
        project_id,
        agent: agent.clone(),
    };
    let interrupted = interrupt_keeping_segment(app, state, &key).await;
    let (active_item, active_channel) = state
        .flow
        .lock()
        .map(|mut flow| {
            let item = flow.running.remove(&key);
            let channel = flow.agent_channel_of(project_id, agent, item.as_deref());
            (item, channel)
        })
        .unwrap_or_default();
    let effective_item = item_id.map(str::to_string).or(active_item);
    let effective_channel = if effective_item.is_some() {
        None
    } else {
        channel_id.or(active_channel)
    };
    let _ = emit_state(app, project_id, agent.clone(), AgentState::Idle, effective_item.as_deref());
    let _ = emit_feed_note_scoped(
        app,
        project_id,
        Speaker::from(agent.clone()),
        crate::i18n::text(locale_from_app(app), "orchestrator.stoppedNote"),
        now_millis()?,
        effective_channel,
        effective_item.as_deref(),
    );
    Ok(interrupted)
}
