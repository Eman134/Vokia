use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::db::{is_stage_finished, DbState};
use crate::i18n::locale_from_app;
use crate::orchestration::stages::STAGE_DONE;
use crate::orchestrator::emit::{
    emit_artifacts_changed, emit_backlog_changed,
};
use crate::session_key::SessionKey;
use crate::state::AppState;

use super::batch_state::base_agent;
use super::branches::BranchOutcome;
use super::leader_wake::{has_open_decision_for, resolve_card_leader, wake_leader_if_needed};
use super::super::set_stage_state;

pub(super) fn wake_for_branch_completion(
    app: &AppHandle,
    state: &AppState,
    key: &SessionKey,
    leader: &Agent,
    agent_name: &str,
    item: &str,
    outcome: &BranchOutcome<'_>,
) -> bool {
    let locale = locale_from_app(app);
    // Quando o retorno não trouxe texto direto (fluxo completo, serial ou retomada após decisão), busca a última fala
    // do próprio agente na thread do card para não acordar o líder com "sem texto adicional" nem com fala de outro agente.
    let worker_base = base_agent(&key.agent);
    let has_parallel_text = outcome
        .parallel_result
        .as_deref()
        .is_some_and(|text| !text.trim().is_empty());
    let flow_reply = (!has_parallel_text)
        .then(|| {
            app.state::<DbState>().db().and_then(|db| {
                db.last_card_reply_by_agent(key.project_id, item, worker_base.as_str())
                    .ok()
                    .flatten()
                    .or_else(|| db.last_card_reply(key.project_id, item).ok().flatten())
            })
        })
        .flatten();
    let body = outcome
        .parallel_result
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .or_else(|| flow_reply.as_deref().map(str::trim).filter(|text| !text.is_empty()))
        .unwrap_or_else(|| crate::i18n::text(locale, "orchestrator.wake.emptyResult"));
    let wake_text = crate::i18n::format(
        locale,
        "orchestrator.wake.delegationDoneCard",
        &[("agent", agent_name), ("item", item), ("result", body)],
    );
    let wake_text = if outcome.planning && outcome.awaits_return {
        format!("{wake_text}\n\n{}", crate::i18n::text(locale, "orchestrator.wake.planMissing"))
    } else {
        wake_text
    };
    wake_leader_if_needed(
        app,
        state,
        key.project_id,
        leader,
        &key.agent,
        Some(item),
        outcome.channel_id,
        wake_text,
        false,
    )
}

pub(super) fn has_pending_plan_stages(app: &AppHandle, project_id: i64, item_id: &str) -> bool {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return false;
    };
    db.plan_stages(project_id, item_id)
        .map(|stages| {
            stages
                .iter()
                .any(|stage| !stage.column.as_deref().is_some_and(is_stage_finished))
        })
        .unwrap_or(false)
}

// Planejamento delegado que termina sem plano nem pergunta era só pesquisa: quem delegou ainda precisa montar o plano.
pub(super) fn planning_left_no_plan(app: &AppHandle, state: &AppState, project_id: i64, item_id: &str, planner: &Agent) -> bool {
    let has_plan = app
        .state::<DbState>()
        .db()
        .is_none_or(|db| db.has_saved_plan(project_id, item_id).unwrap_or(true));
    !has_plan
        && !card_in_progress(app, project_id, item_id)
        && !has_open_decision_for(state, project_id, planner, Some(item_id))
}

pub(super) fn card_in_progress(app: &AppHandle, project_id: i64, item_id: &str) -> bool {
    app.state::<DbState>().db().is_some_and(|db| {
        db.read_card(project_id, item_id)
            .is_ok_and(|card| card.column.as_deref() == Some("In progress"))
    })
}

pub(super) fn card_still_in_progress_with_pending_stages(app: &AppHandle, project_id: i64, item_id: &str) -> bool {
    card_in_progress(app, project_id, item_id) && has_pending_plan_stages(app, project_id, item_id)
}

pub(super) fn sync_completed_branch_stage(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    agent_base: &Agent,
    leader: &Agent,
    parallel: bool,
) {
    if item_id.starts_with("plano-") && item_id.contains('.') {
        let _ = set_stage_state(app, project_id, item_id, STAGE_DONE);
        let _ = emit_artifacts_changed(app, project_id);
        return;
    }
    if !parallel || *agent_base == base_agent(leader) {
        return;
    }
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    let Ok(stages) = db.plan_stages(project_id, item_id) else {
        return;
    };
    let pending_for_agent: Vec<_> = stages
        .iter()
        .filter(|stage| {
            stage.who == agent_base.as_str()
                && !stage.column.as_deref().is_some_and(is_stage_finished)
        })
        .collect();
    let target = if pending_for_agent.len() == 1 {
        pending_for_agent.first().copied()
    } else {
        let in_progress: Vec<_> = pending_for_agent
            .iter()
            .copied()
            .filter(|stage| stage.column.as_deref() == Some("In progress"))
            .collect();
        if in_progress.len() == 1 {
            in_progress.first().copied()
        } else {
            None
        }
    };
    if let Some(stage) = target {
        if db.set_task_stage_state(project_id, &stage.id, STAGE_DONE).is_ok() {
            let _ = emit_backlog_changed(app, project_id);
            let _ = emit_artifacts_changed(app, project_id);
        }
    }
}

// Quem terminou o pedido do usuário deixando critério ou etapa em aberto volta uma vez, com a lista do que falta.
pub(super) fn remind_pending_work(app: &AppHandle, state: &AppState, project_id: i64, agent: &Agent, item: &str, pending: &[String]) {
    let list = pending.iter().map(|work| format!("- {work}")).collect::<Vec<_>>().join("\n");
    let text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.pendingWork", &[("item", item), ("pending", &list)]);
    wake_leader_if_needed(app, state, project_id, agent, agent, Some(item), None, text, false);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn wake_for_branch_stop(
    app: &AppHandle,
    state: &AppState,
    key: &SessionKey,
    leader: &Agent,
    agent_name: &str,
    item_id: &str,
    channel_id: Option<i64>,
    reason: &str,
) {
    if base_agent(leader) == base_agent(&key.agent) {
        return;
    }
    let wake_text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.delegationStoppedCard", &[("agent", agent_name), ("item", item_id), ("reason", reason)]);
    wake_leader_if_needed(
        app,
        state,
        key.project_id,
        leader,
        &key.agent,
        Some(item_id),
        channel_id,
        wake_text,
        false,
    );
}

pub(in crate::orchestrator) fn wake_leader_for_interruption(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: &str,
    from_agent: &Agent,
    reason: &str,
) {
    let Ok(team) = app.state::<AgentRegistry>().team() else {
        return;
    };
    let leader = resolve_card_leader(app, &team, project_id, item_id, None);
    if base_agent(&leader) == base_agent(from_agent) {
        return;
    }
    let base = base_agent(from_agent);
    let agent_name = team.name_of(&base);
    let wake_text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.delegationSilentCard", &[("agent", agent_name), ("item", item_id), ("reason", reason)]);
    wake_leader_if_needed(
        app,
        state,
        project_id,
        &leader,
        from_agent,
        Some(item_id),
        None,
        wake_text,
        false,
    );
}
