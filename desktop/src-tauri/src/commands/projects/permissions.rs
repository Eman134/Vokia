use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::shared::ProjectIdArgs;
use crate::db::{DbState, PermissionResult, PermissionRule};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeletePermissionRuleArgs {
    pub project_id: i64,
    pub tool: String,
    pub command: String,
}

const PERMISSION_RESULTS_LIMIT: i64 = 200;

pub(crate) fn list_permission_rules_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<Vec<PermissionRule>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_permission_rules(args.project_id)
        .map_err(|error| error.to_string())
}

pub(crate) fn list_permission_results_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<Vec<PermissionResult>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.permission_results(args.project_id, PERMISSION_RESULTS_LIMIT)
        .map_err(|error| error.to_string())
}

pub(crate) fn delete_permission_rule_exec(
    app: &AppHandle,
    args: DeletePermissionRuleArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.delete_permission_rule(args.project_id, &args.tool, &args.command)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_permission_rules(
    app: AppHandle,
    project_id: i64,
) -> Result<Vec<PermissionRule>, String> {
    list_permission_rules_exec(&app, ProjectIdArgs { project_id })
}

#[tauri::command]
pub fn delete_permission_rule(
    app: AppHandle,
    project_id: i64,
    tool: String,
    command: String,
) -> Result<(), String> {
    delete_permission_rule_exec(
        &app,
        DeletePermissionRuleArgs {
            project_id,
            tool,
            command,
        },
    )
}

#[tauri::command]
pub fn list_permission_results(
    app: AppHandle,
    project_id: i64,
) -> Result<Vec<PermissionResult>, String> {
    list_permission_results_exec(&app, ProjectIdArgs { project_id })
}
