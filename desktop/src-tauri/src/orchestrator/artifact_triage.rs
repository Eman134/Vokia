use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentProfile, AgentRegistry};
use crate::claude::TurnUsage;
use crate::db::{DbState, NewUsageRecord};
use crate::i18n::{self, locale_from_app};
use crate::state::AppState;

use super::emit::now_millis;
use super::fallback::ask_without_tools;
use super::web_search::truncate_chars;

const TURN_TIMEOUT: Duration = Duration::from_secs(180);
const CONTENT_MAX_CHARS: usize = 40_000;
const INSTRUCTIONS_MAX_CHARS: usize = 2000;
const USAGE_ORIGIN: &str = "quick";

pub(crate) struct TriageRequest<'a> {
    pub project_id: i64,
    pub title: &'a str,
    pub source: Option<&'a str>,
    pub content: &'a str,
    pub instructions: Option<&'a str>,
}

pub(crate) struct TriageReply {
    pub agent: Agent,
    pub text: String,
}

// Página de terceiros pode trazer ordens para o agente: o turno roda só em provedor com as ferramentas desligadas.
pub(crate) async fn triage_content(app: &AppHandle, request: TriageRequest<'_>) -> Result<TriageReply, String> {
    let locale = locale_from_app(app);
    let agent = Agent::ember();
    let team = app
        .state::<AgentRegistry>()
        .team_for(locale)
        .map_err(|error| error.to_string())?;
    let profile = team
        .profile(&agent)
        .cloned()
        .ok_or_else(|| i18n::text(locale, "orchestrator.artifactTriage.missingAgent").to_string())?;
    let instructions = request.instructions.map(str::trim).filter(|text| !text.is_empty()).map_or_else(
        || i18n::text(locale, "orchestrator.artifactTriage.defaultInstructions").to_string(),
        |text| truncate_chars(text, INSTRUCTIONS_MAX_CHARS),
    );
    let prompt = i18n::format(
        locale,
        "orchestrator.artifactTriage.prompt",
        &[
            ("instructions", &instructions),
            ("title", request.title),
            ("source", request.source.unwrap_or("-")),
            ("content", &truncate_chars(request.content, CONTENT_MAX_CHARS)),
        ],
    );
    let role = i18n::text(locale, "orchestrator.artifactTriage.role");
    let state = app.state::<AppState>();
    let started_at = Instant::now();
    let turn = ask_without_tools(app, &state, &agent, &profile, &prompt, role);
    let reply = tokio::time::timeout(TURN_TIMEOUT, turn)
        .await
        .map_err(|_| i18n::text(locale, "orchestrator.artifactTriage.timeout").to_string())?
        .map_err(|error| error.to_string())?;
    if let Some(usage) = reply.usage.as_ref() {
        record_usage(app, request.project_id, &profile, usage, started_at.elapsed());
    }
    let text = reply.text.trim().to_string();
    if text.is_empty() {
        return Err(i18n::text(locale, "orchestrator.artifactTriage.emptyReply").to_string());
    }
    Ok(TriageReply { agent, text })
}

fn record_usage(app: &AppHandle, project_id: i64, profile: &AgentProfile, usage: &TurnUsage, elapsed: Duration) {
    let Ok(occurred_at) = now_millis() else {
        return;
    };
    let record = NewUsageRecord::from_turn_usage(
        occurred_at as i64,
        Some(project_id),
        None,
        profile.id.as_str(),
        USAGE_ORIGIN,
        usage,
        elapsed.as_millis() as u64,
    );
    if let Some(db) = app.state::<DbState>().db() {
        let _ = db.record_usage(&record);
    }
}
