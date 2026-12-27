use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::AUTO_COMPACT_DEFAULT_PERCENT;
use crate::db::{
    DbState, GRANT_SESSION, SETTING_AUTO_TRIAGE, SETTING_PERMISSION_GRANT,
};

use super::super::error::FlowError;

// Banco ausente vira lista vazia, como nas demais leituras do prompt; só as pausas do projeto da troca contam.
pub(super) fn paused_agents(app: &AppHandle, project_id: i64) -> Result<Vec<Agent>, FlowError> {
    let state = app.state::<DbState>();
    let Some(db) = state.db() else {
        return Ok(Vec::new());
    };
    db.project_paused_agents(project_id)
        .map_err(FlowError::Orchestration)
}

pub(super) const AUTO_TRIAGE_ENABLED: &str = "true";

pub(in crate::orchestrator) fn compact_percent(app: &AppHandle) -> Option<u8> {
    app.state::<DbState>()
        .db()
        .and_then(|db| db.auto_compact_percent().ok())
        .unwrap_or(Some(AUTO_COMPACT_DEFAULT_PERCENT))
}

pub(super) fn setting_equals(app: &AppHandle, key: &str, expected: &str) -> Result<bool, FlowError> {
    let state = app.state::<DbState>();
    let Some(db) = state.db() else {
        return Ok(false);
    };
    let settings = db.load_settings().map_err(FlowError::Settings)?;
    Ok(settings.get(key).is_some_and(|value| value == expected))
}

pub(in crate::orchestrator) fn grants_per_session(app: &AppHandle) -> Result<bool, FlowError> {
    setting_equals(app, SETTING_PERMISSION_GRANT, GRANT_SESSION)
}

pub(super) fn auto_triage_enabled(app: &AppHandle) -> Result<bool, FlowError> {
    setting_equals(app, SETTING_AUTO_TRIAGE, AUTO_TRIAGE_ENABLED)
}
