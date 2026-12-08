use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::{DbState, OrchEventRecord};
use crate::orchestrator::git_checkpoint::{
    self, TurnCheckpoint, TurnCheckpointRestore,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListOrchEventsArgs {
    pub project_id: i64,
    #[serde(default)]
    pub item_id: Option<String>,
    #[serde(default)]
    pub before_id: Option<i64>,
    #[serde(default)]
    pub limit: Option<usize>,
}

pub(crate) fn list_orch_events_exec(
    app: &AppHandle,
    args: ListOrchEventsArgs,
) -> Result<Vec<OrchEventRecord>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_orch_events(
        args.project_id,
        args.item_id.as_deref(),
        args.before_id,
        args.limit.unwrap_or(50),
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn list_orch_events(
    app: AppHandle,
    project_id: i64,
    item_id: Option<String>,
    before_id: Option<i64>,
    limit: Option<usize>,
) -> Result<Vec<OrchEventRecord>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        list_orch_events_exec(
            &app,
            ListOrchEventsArgs {
                project_id,
                item_id,
                before_id,
                limit,
            },
        )
    })
    .await
    .map_err(|error| format!("Falha interna ao listar eventos da orquestração: {error}"))?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListTurnCheckpointsArgs {
    pub project_id: i64,
    #[serde(default)]
    pub card_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateTurnCheckpointArgs {
    pub project_id: i64,
    pub card_id: String,
    pub turn: u32,
    #[serde(default)]
    pub label: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RestoreTurnCheckpointArgs {
    pub project_id: i64,
    pub ref_name: String,
}

fn project_repo_dir(app: &AppHandle, project_id: i64) -> Result<PathBuf, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let project = db.project(project_id).map_err(|error| error.to_string())?;
    let trimmed = project.path.trim();
    if trimmed.is_empty() {
        return Err("O projeto não possui pasta local configurada.".to_string());
    }
    Ok(PathBuf::from(trimmed))
}

pub(crate) fn list_turn_checkpoints_exec(
    app: &AppHandle,
    args: ListTurnCheckpointsArgs,
) -> Result<Vec<TurnCheckpoint>, String> {
    let dir = project_repo_dir(app, args.project_id)?;
    git_checkpoint::list_turn_checkpoints(&dir, args.card_id.as_deref())
}

pub(crate) fn create_turn_checkpoint_exec(
    app: &AppHandle,
    args: CreateTurnCheckpointArgs,
) -> Result<TurnCheckpoint, String> {
    let dir = project_repo_dir(app, args.project_id)?;
    git_checkpoint::create_turn_checkpoint(&dir, &args.card_id, args.turn, &args.label)
}

pub(crate) fn restore_turn_checkpoint_exec(
    app: &AppHandle,
    args: RestoreTurnCheckpointArgs,
) -> Result<TurnCheckpointRestore, String> {
    let dir = project_repo_dir(app, args.project_id)?;
    git_checkpoint::restore_turn_checkpoint(&dir, &args.ref_name)
}

#[tauri::command]
pub async fn list_turn_checkpoints(
    app: AppHandle,
    project_id: i64,
    card_id: Option<String>,
) -> Result<Vec<TurnCheckpoint>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        list_turn_checkpoints_exec(&app, ListTurnCheckpointsArgs { project_id, card_id })
    })
    .await
    .map_err(|error| format!("Falha interna ao listar checkpoints: {error}"))?
}

#[tauri::command]
pub async fn create_turn_checkpoint(
    app: AppHandle,
    project_id: i64,
    card_id: String,
    turn: u32,
    label: Option<String>,
) -> Result<TurnCheckpoint, String> {
    tauri::async_runtime::spawn_blocking(move || {
        create_turn_checkpoint_exec(
            &app,
            CreateTurnCheckpointArgs {
                project_id,
                card_id,
                turn,
                label: label.unwrap_or_default(),
            },
        )
    })
    .await
    .map_err(|error| format!("Falha interna ao criar checkpoint: {error}"))?
}

#[tauri::command]
pub async fn restore_turn_checkpoint(
    app: AppHandle,
    project_id: i64,
    ref_name: String,
) -> Result<TurnCheckpointRestore, String> {
    tauri::async_runtime::spawn_blocking(move || {
        restore_turn_checkpoint_exec(
            &app,
            RestoreTurnCheckpointArgs {
                project_id,
                ref_name,
            },
        )
    })
    .await
    .map_err(|error| format!("Falha interna ao restaurar checkpoint: {error}"))?
}
