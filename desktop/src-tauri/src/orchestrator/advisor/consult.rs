use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::claude::TurnUsage;
use crate::db::{DbState, NewUsageRecord};
use crate::events::Speaker;
use crate::i18n::{self, locale_from_app};
use crate::providers::ModelTier;
use crate::state::AppState;

use super::super::advisor_config::{AdvisorConfig, AdvisorMode, AdvisorSettings};
use super::super::emit::{emit_feed_note, emit_feed_note_scoped, now_millis};
use super::super::fallback::ask_with_fallback;
use super::context::card_context;

const TURN_TIMEOUT: Duration = Duration::from_secs(120);
const CONSULT_ACTIVITY_PREFIX: &str = "Advisor consultado por";

// Um turno do Advisor no nível pedido, pela mesma cadeia de fallback dos demais agentes.
pub(super) async fn consult(
    app: &AppHandle,
    project_id: i64,
    item_id: Option<&str>,
    origin: &str,
    tier: ModelTier,
    prompt: &str,
) -> Result<String, String> {
    let locale = locale_from_app(app);
    let state = app.state::<AppState>();
    let team = app
        .state::<crate::agents::AgentRegistry>()
        .team_for(locale)
        .map_err(|error| error.to_string())?;
    let mut profile = team
        .profile(&Agent::advisor())
        .cloned()
        .ok_or_else(|| i18n::text(locale, "orchestrator.advisor.errors.missingAgent").to_string())?;
    profile.model_tier = Some(tier);
    let role = profile.extra_instructions.clone();
    let advisor = Agent::advisor();
    let started_at = Instant::now();
    let turn = ask_with_fallback(app, &state, &advisor, &profile, prompt, &role);
    match tokio::time::timeout(TURN_TIMEOUT, turn).await {
        Ok(Ok(reply)) => {
            let duration_ms = started_at.elapsed().as_millis() as u64;
            record_advisor_usage(app, project_id, item_id, origin, &profile, reply.usage.as_ref(), duration_ms);
            Ok(reply.text)
        }
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err(i18n::text(locale, "orchestrator.advisor.errors.timeout").to_string()),
    }
}

fn record_advisor_usage(
    app: &AppHandle,
    project_id: i64,
    item_id: Option<&str>,
    origin: &str,
    profile: &crate::agents::AgentProfile,
    reply_usage: Option<&TurnUsage>,
    duration_ms: u64,
) {
    let occurred_at = match now_millis() {
        Ok(ms) => ms as i64,
        Err(_) => return,
    };
    let fallback_usage;
    let usage = match reply_usage {
        Some(u) => u,
        None => {
            fallback_usage = TurnUsage {
                provider: (!profile.cli.trim().is_empty()).then(|| profile.cli.clone()),
                model: (!profile.model.trim().is_empty()).then(|| profile.model.clone()),
                ..TurnUsage::default()
            };
            &fallback_usage
        }
    };
    let record = NewUsageRecord::from_turn_usage(
        occurred_at,
        Some(project_id),
        item_id.map(str::to_string),
        Agent::advisor().as_str(),
        origin,
        usage,
        duration_ms,
    );
    if let Some(db) = app.state::<DbState>().db() {
        let _ = db.record_usage(&record);
    }
}

pub(super) fn settings_of(app: &AppHandle, project_id: i64) -> Result<AdvisorSettings, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    Ok(AdvisorConfig::load(db).settings_for(project_id).clone())
}

pub(super) fn note(app: &AppHandle, project_id: i64, text: &str) {
    let _ = emit_feed_note(app, project_id, Speaker::Agent(Agent::advisor()), text, now_millis().unwrap_or(0));
}

pub(super) fn note_scoped(
    app: &AppHandle,
    project_id: i64,
    channel_id: Option<i64>,
    item_id: Option<&str>,
    text: &str,
) {
    let _ = emit_feed_note_scoped(
        app,
        project_id,
        Speaker::Agent(Agent::advisor()),
        text,
        now_millis().unwrap_or(0),
        channel_id,
        item_id,
    );
}

// Consulta de um agente (ou da pessoa) sem descrever nada: o contexto do card vai por conta do backend.
pub(crate) async fn consult_for_agent(
    app: &AppHandle,
    project_id: i64,
    caller: Option<&Agent>,
    item_id: Option<&str>,
    question: Option<&str>,
) -> Result<String, String> {
    let locale = locale_from_app(app);
    let settings = settings_of(app, project_id)?;
    if settings.mode == AdvisorMode::Off {
        return Err(i18n::text(locale, "orchestrator.advisor.errors.disabled").to_string());
    }
    let who = caller.map_or_else(
        || i18n::text(locale, "orchestrator.advisor.callerUser").to_string(),
        ToString::to_string,
    );
    let mut prompt = String::new();
    if let Some(item_id) = item_id {
        let db_state = app.state::<DbState>();
        let db = db_state.require().map_err(|error| error.to_string())?;
        let marker = format!("{CONSULT_ACTIVITY_PREFIX} {who}");
        let used = db
            .read_card(project_id, item_id)
            .map_err(|error| error.to_string())?
            .activity
            .iter()
            .filter(|entry| entry.text.starts_with(&marker))
            .count();
        if used >= usize::try_from(settings.max_consults_per_step).unwrap_or(usize::MAX) {
            return Err(i18n::format(
                locale,
                "orchestrator.advisor.errors.consultLimit",
                &[("limit", &settings.max_consults_per_step.to_string())],
            ));
        }
        prompt.push_str(&card_context(app, project_id, item_id)?);
    }
    prompt.push_str(&format!(
        "\n{}\n",
        i18n::format(locale, "orchestrator.advisor.prompts.consultCaller", &[("who", &who)])
    ));
    if let Some(question) = question.map(str::trim).filter(|question| !question.is_empty()) {
        prompt.push_str(&format!(
            "{}\n",
            i18n::format(locale, "orchestrator.advisor.prompts.consultFocus", &[("question", question)])
        ));
    }
    prompt.push_str(i18n::text(locale, "orchestrator.advisor.prompts.consultInstructions"));
    let origin = if item_id.is_some() { "card" } else { "quick" };
    let reply = consult(app, project_id, item_id, origin, settings.consult_tier, &prompt).await?;
    if let Some(item_id) = item_id {
        let db_state = app.state::<DbState>();
        if let Ok(db) = db_state.require() {
            let _ = db.add_card_activity(project_id, item_id, &format!("{CONSULT_ACTIVITY_PREFIX} {who}."));
        }
    }
    let note_text = i18n::format(
        locale,
        "orchestrator.advisor.notes.consulted",
        &[("who", &who), ("reply", reply.trim())],
    );
    note_scoped(app, project_id, None, item_id, &note_text);
    let reminder = i18n::text(locale, "orchestrator.advisor.prompts.consultReminder");
    Ok(format!("{reply}\n\n{reminder}"))
}
