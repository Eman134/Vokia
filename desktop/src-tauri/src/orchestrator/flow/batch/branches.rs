use tauri::AppHandle;

use crate::agents::{Agent, Team};
use crate::events::Speaker;
use crate::i18n::locale_from_app;
use crate::orchestrator::emit::{
    emit_feed_note_scoped,
    now_millis,
};
use crate::orchestrator::error::FlowError;
use crate::orchestrator::validation;
use crate::session_key::SessionKey;
use crate::state::{AppState, FlowQueue};

use super::batch_state::base_agent;
use super::branch_wake::{card_in_progress, card_still_in_progress_with_pending_stages, has_pending_plan_stages, planning_left_no_plan, remind_pending_work, sync_completed_branch_stage, wake_for_branch_completion, wake_for_branch_stop};
use super::leader_wake::{deliver_notice_feedback, has_open_decision_for, resolve_card_leader, wake_leader_if_needed};
use super::settlements::flush_card_settlements_if_settled;
use super::super::report_failure;

// O card chegou ao fim do fluxo por este agente; a validação final espera o último ramo terminar.
pub(in crate::orchestrator) fn mark_flow_end(
    state: &AppState,
    project_id: i64,
    item_id: &str,
    speaker: &Agent,
) -> Result<(), FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    flow.ended
        .insert((project_id, item_id.to_string()), speaker.clone());
    Ok(())
}

pub(in crate::orchestrator) fn mark_user_order(state: &AppState, project_id: i64, item_id: &str) -> Result<(), FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    flow.close_order(project_id, item_id);
    flow.ordered.insert((project_id, item_id.to_string()));
    Ok(())
}

// Cada troca com card é um ramo dele; a primeira registra o ramo principal.
pub(in crate::orchestrator) fn register_main_branch(
    state: &AppState,
    project_id: i64,
    item_id: Option<&str>,
) -> Result<(), FlowError> {
    let Some(item) = item_id else {
        return Ok(());
    };
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    flow.open_branches
        .entry((project_id, item.to_string()))
        .or_insert(1);
    Ok(())
}

// Um ramo novo do card: linha assíncrona, saída de gateway paralelo ou a entrega da junção.
pub(in crate::orchestrator) fn count_branch(
    state: &AppState,
    project_id: i64,
    item_id: Option<&str>,
) -> Result<(), FlowError> {
    let Some(item) = item_id else {
        return Ok(());
    };
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    *flow
        .open_branches
        .entry((project_id, item.to_string()))
        .or_insert(0) += 1;
    Ok(())
}

pub(in crate::orchestrator) struct BranchOutcome<'a> {
    pub(in crate::orchestrator) item_id: Option<&'a str>,
    pub(in crate::orchestrator) channel_id: Option<i64>,
    pub(in crate::orchestrator) stopped: Option<String>,
    pub(in crate::orchestrator) paused: bool,
    pub(in crate::orchestrator) parallel: bool,
    pub(in crate::orchestrator) batch: Option<u64>,
    pub(in crate::orchestrator) parallel_result: Option<String>,
    pub(in crate::orchestrator) reply_to: Option<&'a Agent>,
    pub(in crate::orchestrator) awaits_return: bool,
    pub(in crate::orchestrator) planning: bool,
    pub(in crate::orchestrator) feedback: bool,
    pub(in crate::orchestrator) interrupted_by_user: bool,
    pub(in crate::orchestrator) serial_worker: Option<&'a Agent>,
}

impl BranchOutcome<'_> {
    // Fluxo completo repassado (nem ramo paralelo, nem consulta) não tem a quem voltar: quem repassou já saiu de cena.
    fn waiting_requester(&self) -> Option<&Agent> {
        self.reply_to.filter(|_| self.parallel || self.awaits_return)
    }
}

// O ramo terminou (concluído ou não). Limpa a delegação ativa, fecha o ramo e acorda o líder quando necessário.
pub(in crate::orchestrator) async fn release_branch(
    app: &AppHandle,
    state: &AppState,
    team: &Team,
    key: &SessionKey,
    mut outcome: BranchOutcome<'_>,
) {
    if let Ok(mut flow) = state.flow.lock() {
        flow.active_delegations.remove(&(
            key.project_id,
            key.agent.clone(),
            outcome.item_id.map(str::to_string),
        ));
    }
    // Quem parou foi o usuário: ninguém é acordado para retomar ou redelegar o que ele mandou parar.
    let wakes = !outcome.interrupted_by_user;
    if outcome.feedback {
        if wakes {
            finish_feedback_branch(app, state, team, key, &outcome).await;
        }
        return;
    }
    let Some(item) = outcome.item_id else {
        if wakes && (outcome.parallel || outcome.stopped.is_some()) && outcome.batch.is_none() {
            if let Some(requester) = outcome
                .reply_to
                .filter(|agent| base_agent(agent) != base_agent(&key.agent))
            {
                let base = base_agent(&key.agent);
                let agent_name = team.name_of(&base);
                if let Some(reason) = outcome.stopped.as_deref().filter(|_| !outcome.paused) {
                    let wake_text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.delegationStopped", &[("agent", agent_name), ("reason", reason)]);
                    wake_leader_if_needed(
                        app,
                        state,
                        key.project_id,
                        requester,
                        &key.agent,
                        None,
                        outcome.channel_id,
                        wake_text,
                        false,
                    );
                } else if let Some(result) = outcome.parallel_result {
                    let wake_text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.delegationDone", &[("agent", agent_name), ("result", &result)]);
                    wake_leader_if_needed(
                        app,
                        state,
                        key.project_id,
                        requester,
                        &key.agent,
                        None,
                        outcome.channel_id,
                        wake_text,
                        false,
                    );
                }
            }
        }
        return;
    };
    let failed = outcome.stopped.is_some();
    outcome.awaits_return |= outcome.planning
        && !failed
        && !outcome.paused
        && planning_left_no_plan(app, state, key.project_id, item, &key.agent);
    let leader = resolve_card_leader(app, team, key.project_id, item, outcome.waiting_requester());
    let base = outcome.serial_worker.map(base_agent).unwrap_or_else(|| base_agent(&key.agent));
    let agent_name = team.name_of(&base);
    let completion_key = outcome.serial_worker.map_or_else(
        || key.clone(),
        |worker| SessionKey { project_id: key.project_id, agent: worker.clone() },
    );
    // Não marca a etapa como concluída se o turno abriu decisão pendente (STAGE_WAITING)
    // ou delegou/ramificou trabalho assíncrono ainda em aberto (`open_branches > 1`).
    let waiting_decision = has_open_decision_for(state, key.project_id, &base, Some(item));
    let has_other_open_branches = state
        .flow
        .lock()
        .ok()
        .and_then(|flow| flow.open_branches.get(&(key.project_id, item.to_string())).copied())
        .is_some_and(|count| count > 1);
    if !failed && !outcome.paused && !waiting_decision && !has_other_open_branches {
        sync_completed_branch_stage(
            app,
            key.project_id,
            item,
            &base,
            &leader,
            outcome.parallel || outcome.serial_worker.is_some(),
        );
    }
    if let Some(reason) = outcome.stopped.as_deref() {
        let text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.branchStoppedNote", &[("agent", agent_name), ("item", item), ("reason", reason)]);
        if let Ok(time) = now_millis() {
            let _ = emit_feed_note_scoped(
                app,
                key.project_id,
                Speaker::from(leader.clone()),
                &text,
                time,
                outcome.channel_id,
                Some(item),
            );
        }
    }
    let branch_closed = close_branch(state, key.project_id, item, failed);
    if let Some((Some(speaker), finished)) = branch_closed {
        if let Err(error) =
            validation::on_flow_end(app, state, team, key.project_id, item, &speaker, finished)
                .await
        {
            let _ = report_failure(app, key.project_id, &error);
        }
        if !finished && outcome.batch.is_none() && !outcome.paused && wakes {
            if let Some(reason) = outcome.stopped.as_deref() {
                wake_for_branch_stop(
                    app,
                    state,
                    key,
                    &leader,
                    agent_name,
                    item,
                    outcome.channel_id,
                    reason,
                );
            }
        } else if finished
            && outcome.batch.is_none()
            && !outcome.paused
            && base_agent(&leader) != base
            && card_still_in_progress_with_pending_stages(app, key.project_id, item)
        {
            wake_for_branch_completion(app, state, &completion_key, &leader, agent_name, item, &outcome);
        }
        flush_card_settlements_if_settled(app, state, key.project_id, item, None);
        return;
    }
    if outcome.batch.is_some() {
        if branch_closed.is_some() {
            flush_card_settlements_if_settled(app, state, key.project_id, item, None);
        }
        return;
    }
    if let Some(reason) = outcome.stopped.as_deref() {
        if !outcome.paused && wakes {
            wake_for_branch_stop(
                app,
                state,
                key,
                &leader,
                agent_name,
                item,
                outcome.channel_id,
                reason,
            );
        }
        if branch_closed.is_some() {
            flush_card_settlements_if_settled(app, state, key.project_id, item, None);
        }
        return;
    }
    let mut requester_resumes = false;
    let leader_continues = branch_closed.is_some()
        && base_agent(&leader) != base
        && (outcome.parallel || outcome.awaits_return || has_pending_plan_stages(app, key.project_id, item));
    if leader_continues {
        let woken = wake_for_branch_completion(app, state, &completion_key, &leader, agent_name, item, &outcome);
        requester_resumes = woken && outcome.awaits_return;
    }
    // Quem consultou ainda vai concluir o pedido: o encerramento sai quando o turno dele fechar.
    if branch_closed.is_some() && !requester_resumes {
        if !outcome.paused {
            settle_user_order(app, state, team, key, &leader, item, leader_continues).await;
        }
        flush_card_settlements_if_settled(app, state, key.project_id, item, None);
    }
}

// Aviso devolve a resposta a quem avisou; no retorno do aviso (`reply_to = None`), só executa `on_flow_end`
// se o próprio agente marcou fim do fluxo (`submit_for_review`) sem outros ramos abertos.
async fn finish_feedback_branch(
    app: &AppHandle,
    state: &AppState,
    team: &Team,
    key: &SessionKey,
    outcome: &BranchOutcome<'_>,
) {
    if outcome.reply_to.is_some() {
        deliver_notice_feedback(app, state, team, key, outcome);
        return;
    }
    let Some(item) = outcome.item_id else {
        return;
    };
    let ended = state.flow.lock().ok().and_then(|mut flow| {
        let branch = (key.project_id, item.to_string());
        if flow.open_branches.get(&branch).copied().unwrap_or(0) > 0 {
            return None;
        }
        flow.ended.remove(&branch)
    });
    if let Some(speaker) = ended {
        if let Err(error) =
            validation::on_flow_end(app, state, team, key.project_id, item, &speaker, true).await
        {
            let _ = report_failure(app, key.project_id, &error);
        }
    }
}

// Sem isto o card ficaria "In progress" sem ninguém nele quando o agente termina e esquece de chamar submit_for_review.
async fn settle_user_order(
    app: &AppHandle,
    state: &AppState,
    team: &Team,
    key: &SessionKey,
    leader: &Agent,
    item: &str,
    leader_continues: bool,
) {
    let target = base_agent(leader);
    if has_open_decision_for(state, key.project_id, &target, Some(item)) || !card_in_progress(app, key.project_id, item) {
        return;
    }
    let pending = validation::pending_card_work(app, key.project_id, item);
    if !pending.is_empty() && leader_continues {
        return;
    }
    let remind = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        if !flow.is_order_settled(key.project_id, item) {
            return;
        }
        let remind = flow.record_progress_reminder(key.project_id, item, &pending);
        if !remind {
            flow.close_order(key.project_id, item);
        }
        remind
    };
    if remind {
        remind_pending_work(app, state, key.project_id, &target, item, &pending);
        return;
    }
    if let Err(error) = validation::on_flow_end(app, state, team, key.project_id, item, &target, true).await {
        let _ = report_failure(app, key.project_id, &error);
    }
}

// Fecha um ramo do card. Devolve None enquanto restam ramos abertos; no último, o agente que chegou ao fim (se algum
// chegou) e se todos os ramos terminaram sem parar por erro.
pub(in crate::orchestrator) fn close_branch(
    state: &AppState,
    project_id: i64,
    item: &str,
    failed: bool,
) -> Option<(Option<Agent>, bool)> {
    let mut flow = state.flow.lock().ok()?;
    let branch = (project_id, item.to_string());
    if failed {
        flow.stopped.insert(branch.clone());
    }
    let open = flow.open_branches.get(&branch).copied().unwrap_or(0);
    if open > 1 {
        flow.open_branches.insert(branch, open - 1);
        return None;
    }
    flow.open_branches.remove(&branch);
    let finished = !flow.stopped.remove(&branch);
    Some((flow.ended.remove(&branch), finished))
}

pub(super) fn has_open_branch_for_card(flow: &FlowQueue, project_id: i64, item_id: &str) -> bool {
    flow.open_branches
        .get(&(project_id, item_id.to_string()))
        .copied()
        .unwrap_or(0)
        > 0
}

pub(super) fn has_open_batch_for_card(flow: &FlowQueue, project_id: i64, item_id: &str) -> bool {
    flow.batches
        .values()
        .any(|batch| batch.project_id == project_id && batch.item_id.as_deref() == Some(item_id))
}
