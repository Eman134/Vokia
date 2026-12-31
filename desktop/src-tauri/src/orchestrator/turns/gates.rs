use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{
    load_recent_work_steps_safe, work_steps_session_key, DbState,
};
use crate::session_key::SessionKey;
use crate::state::AppState;
use crate::task::Cache;

use super::exchange::Exchange;
use super::super::economy::ModelPolicy;
use super::super::error::FlowError;

pub(super) fn speaker_usage_limit_paused(
    exchange: &Exchange<'_>,
    speaker: &Agent,
    turn_provider: Option<&str>,
    turn_model: Option<&str>,
) -> bool {
    let now_ms = crate::usage::now_millis();
    if let Some(provider) = turn_provider.filter(|p| !p.trim().is_empty()) {
        return exchange
            .state
            .usage
            .is_provider_paused_by_limit(provider, turn_model, now_ms);
    }
    let Some(profile) = exchange.team.profile(speaker) else {
        return false;
    };
    let providers = exchange.app.state::<crate::providers::ProviderRegistry>();
    let global_active = super::super::fallback::load_global_active_llm(exchange.app);
    let global_fallback = super::super::fallback::load_global_fallback(exchange.app);
    let candidates = super::super::fallback::resolve_candidates_with(
        speaker,
        profile,
        &providers,
        exchange.state,
        global_active.as_ref(),
        &global_fallback,
        Some(exchange.project.mode),
        &ModelPolicy {
            agent: Some(speaker.clone()),
            route: None,
        },
    );
    if let Some(first) = candidates.first() {
        return exchange.state.usage.is_provider_paused_by_limit(
            &first.cli,
            Some(&first.model),
            now_ms,
        );
    }
    let (cli, model) = super::super::fallback::economy_target(profile, &providers, exchange.state.economy.level())
        .map_or((profile.cli.as_str(), profile.model.as_str()), |target| {
            (target.cli.as_str(), target.model.as_deref().unwrap_or_default())
        });
    exchange
        .state
        .usage
        .is_provider_paused_by_limit(cli, Some(model), now_ms)
}

pub(super) fn has_pending_decision_for(state: &AppState, project_id: i64, speaker: &Agent) -> bool {
    state.decisions.lock().is_ok_and(|decisions| {
        decisions
            .values()
            .any(|decision| decision.project_id == project_id && &decision.agent == speaker)
    })
}

pub(super) fn has_pending_queued_job(state: &AppState, key: &SessionKey) -> bool {
    state
        .flow
        .lock()
        .is_ok_and(|flow| flow.pending.get(key).is_some_and(|queue| !queue.is_empty()))
}

pub(super) fn is_turn_leader(exchange: &Exchange<'_>, speaker: &Agent) -> bool {
    let Some(snapshot) = exchange.orchestration else {
        return false;
    };
    snapshot.settings.leader_agent == speaker.as_str()
        || snapshot
            .teams
            .iter()
            .any(|team| team.leader_agent.as_deref() == Some(speaker.as_str()))
}

pub(super) fn card_continuation_gates(exchange: &Exchange<'_>, visible: &str) -> (bool, bool) {
    let plan_ready_in_reply = crate::plan_proposal::contains_plan_ready(visible);
    let Some(item_id) = exchange.item_id else {
        return (plan_ready_in_reply, false);
    };
    let db_state = exchange.app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return (plan_ready_in_reply, false);
    };
    let Ok(card) = db.read_card(exchange.key.project_id, item_id) else {
        return (plan_ready_in_reply, false);
    };
    let unapproved_plan = matches!(card.state.as_str(), "triagem" | "gerando" | "proposto");
    let column = card.column.as_deref().unwrap_or("Backlog");
    let blocked_column = !matches!(column, "In progress" | "In review");
    (plan_ready_in_reply || unapproved_plan, blocked_column)
}

// Resposta que apresenta #plano-pronto sem que o plano esteja gravado no card: o agente narrou o que não fez.
pub(super) fn plan_claimed_but_unsaved(exchange: &Exchange<'_>, visible: &str) -> bool {
    let Some(item_id) = exchange.item_id else {
        return false;
    };
    let db_state = exchange.app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return false;
    };
    crate::plan_proposal::contains_plan_ready(visible)
        && db.has_saved_plan(exchange.key.project_id, item_id).is_ok_and(|saved| !saved)
}

pub(super) fn has_open_plan_criteria(exchange: &Exchange<'_>) -> bool {
    if let (Some(item_id), Some(db)) = (exchange.item_id, exchange.app.state::<DbState>().db()) {
        if let Ok(criteria) = db.plan_criteria(exchange.key.project_id, item_id) {
            return criteria.iter().any(|c| !c.done);
        }
    }
    false
}

pub(super) fn load_pending_verification_items(exchange: &Exchange<'_>) -> Vec<String> {
    let mut items = Vec::new();
    if let (Some(item_id), Some(db)) = (exchange.item_id, exchange.app.state::<DbState>().db()) {
        if let Ok(criteria) = db.plan_criteria(exchange.key.project_id, item_id) {
            for criterion in criteria.into_iter().filter(|c| !c.done) {
                items.push(format!("{}: {}", criterion.id, criterion.text));
            }
        }
    }
    if items.is_empty()
        && exchange.definition.verify
        && !exchange.definition.criterion.trim().is_empty()
    {
        items.push(exchange.definition.criterion.trim().to_string());
    }
    items
}

pub(super) fn load_recent_work_steps_for(
    app: &AppHandle,
    project_id: i64,
    speaker: &Agent,
    item_id: Option<&str>,
) -> Vec<String> {
    let db_state = app.state::<DbState>();
    let session_key = work_steps_session_key(project_id, speaker.as_str(), item_id);
    load_recent_work_steps_safe(db_state.db(), project_id, speaker.as_str(), &session_key, 10)
        .into_iter()
        .map(|record| record.block)
        .collect()
}

pub(crate) fn with_cache<T>(
    state: &AppState,
    project_id: i64,
    action: impl FnOnce(&mut Cache) -> Result<T, String>,
) -> Result<T, FlowError> {
    let mut caches = state.cache.lock().map_err(|_| FlowError::CachePoisoned)?;
    action(caches.entry(project_id).or_default()).map_err(FlowError::Cache)
}
