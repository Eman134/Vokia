use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetExecutionModeArgs {
    #[serde(flatten)]
    pub origin: ExecutionOrigin,
    pub mode: ExecutionMode,
}

// Só a interface muda o modo: agentes nunca afrouxam as próprias permissões.
pub(crate) fn set_execution_mode_exec(app: &AppHandle, args: SetExecutionModeArgs) -> Result<(), String> {
    app.state::<AppState>()
        .permissions
        .set_mode(app, args.origin, args.mode)
        .map_err(|error| error.to_string())
}

pub(crate) fn get_execution_mode_exec(
    app: &AppHandle,
    origin: ExecutionOrigin,
) -> Result<ExecutionMode, String> {
    Ok(app.state::<AppState>().permissions.mode(app, &origin))
}

#[tauri::command]
pub fn set_execution_mode(app: AppHandle, origin: ExecutionOrigin, mode: ExecutionMode) -> Result<(), String> {
    set_execution_mode_exec(&app, SetExecutionModeArgs { origin, mode })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetPrototypeModeArgs {
    pub project_id: i64,
    pub active: bool,
}

#[tauri::command]
pub fn get_execution_mode(app: AppHandle, origin: ExecutionOrigin) -> Result<ExecutionMode, String> {
    get_execution_mode_exec(&app, origin)
}

#[tauri::command]
pub fn set_prototype_mode(app: AppHandle, project_id: i64, active: bool) -> Result<(), String> {
    let args = SetPrototypeModeArgs { project_id, active };
    app.state::<AppState>()
        .permissions
        .set_prototype_mode(args.project_id, args.active)
        .map_err(|error| error.to_string())
}
