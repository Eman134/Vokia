use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::orchestrator::{self};

use super::items::BacklogItemArgs;
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReturnTaskArgs {
    pub project_id: i64,
    pub item_id: String,
    pub motive: String,
}

// Devolve a task concluída ao líder: o motivo é obrigatório e o card volta a In progress.
pub(crate) async fn return_task_exec(app: &AppHandle, args: ReturnTaskArgs) -> Result<(), String> {
    orchestrator::return_task(
        app,
        &app.state::<AppState>(),
        args.project_id,
        &args.item_id,
        &args.motive,
    )
    .await
    .map_err(|error| error.to_string())
}

// Interrompe qualquer execução ou fila em andamento de um card e o devolve para Ready.
pub(crate) async fn stop_task_run_exec(
    app: &AppHandle,
    args: BacklogItemArgs,
) -> Result<bool, String> {
    orchestrator::stop_task_flow(
        app,
        &app.state::<AppState>(),
        args.project_id,
        &args.item_id,
    )
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn return_task(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    motive: String,
) -> Result<(), String> {
    return_task_exec(
        &app,
        ReturnTaskArgs {
            project_id,
            item_id,
            motive,
        },
    )
    .await
}

#[tauri::command]
pub async fn stop_task_run(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<bool, String> {
    stop_task_run_exec(
        &app,
        BacklogItemArgs {
            project_id,
            item_id,
        },
    )
    .await
}
