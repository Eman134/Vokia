use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::{DbState, InterruptedRun};
use crate::orchestrator::{self, RequestOutcome};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InterruptedRunArgs {
    pub id: i64,
}

pub(crate) fn list_interrupted_runs_exec(app: &AppHandle) -> Result<Vec<InterruptedRun>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.interrupted_runs().map_err(|error| error.to_string())
}

pub(crate) async fn resume_interrupted_run_exec(
    app: &AppHandle,
    args: InterruptedRunArgs,
) -> Result<RequestOutcome, String> {
    orchestrator::resume_run(app, &app.state::<AppState>(), args.id)
        .await
        .map_err(|error| error.to_string())
}

pub(crate) fn discard_interrupted_run_exec(
    app: &AppHandle,
    args: InterruptedRunArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.discard_interrupted_run(args.id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_interrupted_runs(app: AppHandle) -> Result<Vec<InterruptedRun>, String> {
    list_interrupted_runs_exec(&app)
}

#[tauri::command]
pub async fn resume_interrupted_run(app: AppHandle, id: i64) -> Result<RequestOutcome, String> {
    resume_interrupted_run_exec(&app, InterruptedRunArgs { id }).await
}

#[tauri::command]
pub fn discard_interrupted_run(app: AppHandle, id: i64) -> Result<(), String> {
    discard_interrupted_run_exec(&app, InterruptedRunArgs { id })
}
