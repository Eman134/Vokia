use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{DbState, ProjectCardSettings};
use crate::projects::github_items;
use crate::projects::linear;

use super::super::backlog::ProjectIdArgs;
use super::load_tracking;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectCardSettingsView {
    #[serde(flatten)]
    settings: ProjectCardSettings,
    github_repo: Option<String>,
    gh_installed: bool,
    linear_key_configured: bool,
    linear_key_env: &'static str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetProjectCardSettingsArgs {
    pub project_id: i64,
    #[serde(flatten)]
    pub settings: ProjectCardSettings,
}

pub(crate) async fn get_project_card_settings_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<ProjectCardSettingsView, String> {
    let tracking = load_tracking(app, args.project_id)?;
    let github_repo = crate::projects::inspect_folder(&tracking.project_dir.to_string_lossy())
        .await
        .ok()
        .and_then(|info| info.github_repo().map(str::to_string));
    Ok(ProjectCardSettingsView {
        settings: tracking.settings,
        github_repo,
        gh_installed: github_items::gh_installed(),
        linear_key_configured: linear::api_key_configured(),
        linear_key_env: linear::API_KEY_ENV,
    })
}

pub(crate) fn set_project_card_settings_exec(
    app: &AppHandle,
    args: SetProjectCardSettingsArgs,
) -> Result<ProjectCardSettings, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.save_card_settings(args.project_id, &args.settings)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_project_card_settings(
    app: AppHandle,
    project_id: i64,
) -> Result<ProjectCardSettingsView, String> {
    get_project_card_settings_exec(&app, ProjectIdArgs { project_id }).await
}

#[tauri::command]
pub fn set_project_card_settings(
    app: AppHandle,
    project_id: i64,
    settings: ProjectCardSettings,
) -> Result<ProjectCardSettings, String> {
    set_project_card_settings_exec(&app, SetProjectCardSettingsArgs { project_id, settings })
}
