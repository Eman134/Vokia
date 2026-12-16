use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::repo::{active_agent_on_card, card_id_from_ref, card_repo_dir};
use crate::commands::blocking::run_blocking;
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::git_checkpoint::{self, TurnCheckpoint, TurnCheckpointRestore};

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

// Restaurar e inspecionar recebem os mesmos argumentos: a ref e o card opcional.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CheckpointRefArgs {
    pub project_id: i64,
    pub ref_name: String,
    #[serde(default)]
    pub card_id: Option<String>,
}

pub(crate) type RestoreTurnCheckpointArgs = CheckpointRefArgs;
pub(crate) type PreviewTurnCheckpointArgs = CheckpointRefArgs;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DiffTurnCheckpointsArgs {
    pub project_id: i64,
    pub from_ref: String,
    #[serde(default)]
    pub to_ref: Option<String>,
    #[serde(default)]
    pub card_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnCheckpointPreview {
    pub ref_name: String,
    pub files_count: usize,
    pub agent_busy: bool,
    pub busy_agent: Option<String>,
}

pub(crate) fn list_turn_checkpoints_exec(
    app: &AppHandle,
    args: ListTurnCheckpointsArgs,
) -> Result<Vec<TurnCheckpoint>, String> {
    let dir = card_repo_dir(app, args.project_id, args.card_id.as_deref())?;
    git_checkpoint::list_turn_checkpoints(&dir, args.card_id.as_deref())
}

pub(crate) fn create_turn_checkpoint_exec(
    app: &AppHandle,
    args: CreateTurnCheckpointArgs,
) -> Result<TurnCheckpoint, String> {
    let dir = card_repo_dir(app, args.project_id, Some(&args.card_id))?;
    git_checkpoint::create_turn_checkpoint(&dir, &args.card_id, args.turn, &args.label)
}

pub(crate) fn preview_turn_checkpoint_exec(
    app: &AppHandle,
    args: PreviewTurnCheckpointArgs,
) -> Result<TurnCheckpointPreview, String> {
    let inferred = args.card_id.or_else(|| card_id_from_ref(&args.ref_name));
    let dir = card_repo_dir(app, args.project_id, inferred.as_deref())?;
    let files_count = git_checkpoint::count_restore_files(&dir, &args.ref_name)?;
    let busy_agent = active_agent_on_card(app, args.project_id, inferred.as_deref());
    Ok(TurnCheckpointPreview {
        ref_name: args.ref_name,
        files_count,
        agent_busy: busy_agent.is_some(),
        busy_agent,
    })
}

pub(crate) fn restore_turn_checkpoint_exec(
    app: &AppHandle,
    args: RestoreTurnCheckpointArgs,
) -> Result<TurnCheckpointRestore, String> {
    let inferred = args.card_id.or_else(|| card_id_from_ref(&args.ref_name));
    if let Some(agent) = active_agent_on_card(app, args.project_id, inferred.as_deref()) {
        return Err(i18n::format(
            locale_from_app(app),
            "commands.delivery.restoreWhileBusy",
            &[("agent", &agent)],
        ));
    }
    let dir = card_repo_dir(app, args.project_id, inferred.as_deref())?;
    git_checkpoint::restore_turn_checkpoint(&dir, &args.ref_name)
}

pub(crate) fn diff_turn_checkpoints_exec(
    app: &AppHandle,
    args: DiffTurnCheckpointsArgs,
) -> Result<String, String> {
    let inferred = args.card_id.or_else(|| card_id_from_ref(&args.from_ref));
    let dir = card_repo_dir(app, args.project_id, inferred.as_deref())?;
    git_checkpoint::diff_turn_checkpoints(&dir, &args.from_ref, args.to_ref.as_deref())
}

#[tauri::command]
pub async fn list_turn_checkpoints(
    app: AppHandle,
    project_id: i64,
    card_id: Option<String>,
) -> Result<Vec<TurnCheckpoint>, String> {
    let args = ListTurnCheckpointsArgs {
        project_id,
        card_id,
    };
    let worker = app.clone();
    run_blocking(
        &app,
        "commandsExt.delivery.listCheckpointsFailed",
        move || list_turn_checkpoints_exec(&worker, args),
    )
    .await
}

#[tauri::command]
pub async fn create_turn_checkpoint(
    app: AppHandle,
    project_id: i64,
    card_id: String,
    turn: u32,
    label: Option<String>,
) -> Result<TurnCheckpoint, String> {
    let args = CreateTurnCheckpointArgs {
        project_id,
        card_id,
        turn,
        label: label.unwrap_or_default(),
    };
    let worker = app.clone();
    run_blocking(
        &app,
        "commandsExt.delivery.createCheckpointFailed",
        move || create_turn_checkpoint_exec(&worker, args),
    )
    .await
}

#[tauri::command]
pub async fn restore_turn_checkpoint(
    app: AppHandle,
    project_id: i64,
    ref_name: String,
    card_id: Option<String>,
) -> Result<TurnCheckpointRestore, String> {
    let args = RestoreTurnCheckpointArgs {
        project_id,
        ref_name,
        card_id,
    };
    let worker = app.clone();
    run_blocking(
        &app,
        "commandsExt.delivery.restoreCheckpointFailed",
        move || restore_turn_checkpoint_exec(&worker, args),
    )
    .await
}

#[tauri::command]
pub async fn preview_turn_checkpoint(
    app: AppHandle,
    project_id: i64,
    ref_name: String,
    card_id: Option<String>,
) -> Result<TurnCheckpointPreview, String> {
    let args = PreviewTurnCheckpointArgs {
        project_id,
        ref_name,
        card_id,
    };
    let worker = app.clone();
    run_blocking(
        &app,
        "commandsExt.delivery.previewCheckpointFailed",
        move || preview_turn_checkpoint_exec(&worker, args),
    )
    .await
}

#[tauri::command]
pub async fn diff_turn_checkpoints(
    app: AppHandle,
    project_id: i64,
    from_ref: String,
    to_ref: Option<String>,
    card_id: Option<String>,
) -> Result<String, String> {
    let args = DiffTurnCheckpointsArgs {
        project_id,
        from_ref,
        to_ref,
        card_id,
    };
    let worker = app.clone();
    run_blocking(
        &app,
        "commandsExt.delivery.diffCheckpointsFailed",
        move || diff_turn_checkpoints_exec(&worker, args),
    )
    .await
}
