use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::DbState;
use crate::orchestrator::advisor::consult_for_agent;
use crate::orchestrator::advisor_config::{AdvisorConfig, AdvisorSettings};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetAdvisorConfigArgs {
    // Ausente altera o padrão do app; presente, só aquele projeto.
    pub project_id: Option<i64>,
    // Ausente com projeto devolve o projeto ao padrão.
    pub settings: Option<AdvisorSettings>,
}

pub(crate) fn get_advisor_config_exec(app: &AppHandle) -> Result<AdvisorConfig, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    Ok(AdvisorConfig::load(db))
}

pub(crate) fn set_advisor_config_exec(
    app: &AppHandle,
    args: SetAdvisorConfigArgs,
) -> Result<AdvisorConfig, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let config = AdvisorConfig::load(db).with_settings(args.project_id, args.settings)?;
    config.save(db)?;
    Ok(config)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AskAdvisorArgs {
    pub project_id: Option<i64>,
    pub item_id: Option<String>,
    pub question: Option<String>,
}

pub(crate) async fn ask_advisor_exec(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    args: AskAdvisorArgs,
) -> Result<String, String> {
    let project_id = bound_project_id
        .or(args.project_id)
        .ok_or_else(|| "Informe o projeto em `projectId`.".to_string())?;
    consult_for_agent(app, project_id, caller, args.item_id.as_deref(), args.question.as_deref()).await
}

#[tauri::command]
pub fn get_advisor_config(app: AppHandle) -> Result<AdvisorConfig, String> {
    get_advisor_config_exec(&app)
}

#[tauri::command]
pub fn set_advisor_config(
    app: AppHandle,
    project_id: Option<i64>,
    settings: Option<AdvisorSettings>,
) -> Result<AdvisorConfig, String> {
    set_advisor_config_exec(&app, SetAdvisorConfigArgs { project_id, settings })
}
