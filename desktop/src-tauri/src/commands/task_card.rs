use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::{BacklogItem, DbState, LinkedArtifact, StoredDecision, TaskExecution};
use crate::events::VokiaEvent;
use crate::orchestrator::{decision_store, emit_backlog_changed, task_card};
use crate::orchestrator::task_card::TaskCardSnapshot;
use crate::state::AppState;

const ANSWERED_DECISIONS_LIMIT: i64 = 200;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaskCardArgs {
    pub project_id: i64,
    pub item_id: String,
    #[serde(default)]
    pub execution_id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaskRunArgs {
    pub project_id: i64,
    pub item_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StageReviewGateArgs {
    pub project_id: i64,
    pub stage_id: String,
    pub enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PendingDecisionsArgs {
    #[serde(default)]
    pub project_id: Option<i64>,
}

fn card_of(app: &AppHandle, execution: TaskExecution) -> Result<TaskCardSnapshot, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    task_card::build_task_card(db, &app.state::<AppState>(), execution).map_err(|error| error.to_string())
}

pub(crate) fn get_task_card_exec(app: &AppHandle, args: TaskCardArgs) -> Result<Option<TaskCardSnapshot>, String> {
    let execution = {
        let db_state = app.state::<DbState>();
        let db = db_state.require().map_err(|error| error.to_string())?;
        let root = task_card::execution_root(db, args.project_id, &args.item_id);
        match args.execution_id {
            Some(id) => Some(db.task_execution(args.project_id, id).map_err(|error| error.to_string())?),
            None => db
                .executions_of(args.project_id, &root)
                .map_err(|error| error.to_string())?
                .pop(),
        }
    };
    execution.map(|execution| card_of(app, execution)).transpose()
}

pub(crate) fn list_task_cards_exec(app: &AppHandle, args: TaskRunArgs) -> Result<Vec<TaskCardSnapshot>, String> {
    let executions = {
        let db_state = app.state::<DbState>();
        let db = db_state.require().map_err(|error| error.to_string())?;
        let root = task_card::execution_root(db, args.project_id, &args.item_id);
        db.executions_of(args.project_id, &root).map_err(|error| error.to_string())?
    };
    executions.into_iter().map(|execution| card_of(app, execution)).collect()
}

pub(crate) fn pause_task_run_exec(app: &AppHandle, args: TaskRunArgs) -> Result<TaskExecution, String> {
    task_card::pause(app, args.project_id, &args.item_id).map_err(|error| error.to_string())
}

pub(crate) fn resume_task_run_exec(app: &AppHandle, args: TaskRunArgs) -> Result<TaskExecution, String> {
    task_card::resume(app, args.project_id, &args.item_id).map_err(|error| error.to_string())
}

pub(crate) fn set_stage_review_gate_exec(app: &AppHandle, args: StageReviewGateArgs) -> Result<BacklogItem, String> {
    let stage = {
        let db_state = app.state::<DbState>();
        let db = db_state.require().map_err(|error| error.to_string())?;
        db.set_review_gate(args.project_id, &args.stage_id, args.enabled)
            .map_err(|error| error.to_string())?
    };
    emit_backlog_changed(app, args.project_id).map_err(|error| error.to_string())?;
    Ok(stage)
}

pub(crate) fn list_pending_decisions_exec(app: &AppHandle, args: PendingDecisionsArgs) -> Result<Vec<VokiaEvent>, String> {
    decision_store::pending_events(&app.state::<AppState>(), args.project_id).map_err(|error| error.to_string())
}

pub(crate) fn list_answered_decisions_exec(app: &AppHandle, args: PendingDecisionsArgs) -> Result<Vec<StoredDecision>, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    db.answered_decisions(args.project_id, ANSWERED_DECISIONS_LIMIT)
        .map_err(|error| error.to_string())
}

pub(crate) fn list_item_artifacts_exec(app: &AppHandle, args: TaskCardArgs) -> Result<Vec<LinkedArtifact>, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    let root = task_card::execution_root(db, args.project_id, &args.item_id);
    db.item_artifacts(args.project_id, &root, args.execution_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_task_card(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    execution_id: Option<i64>,
) -> Result<Option<TaskCardSnapshot>, String> {
    get_task_card_exec(&app, TaskCardArgs { project_id, item_id, execution_id })
}

#[tauri::command]
pub fn list_task_cards(app: AppHandle, project_id: i64, item_id: String) -> Result<Vec<TaskCardSnapshot>, String> {
    list_task_cards_exec(&app, TaskRunArgs { project_id, item_id })
}

#[tauri::command]
pub fn pause_task_run(app: AppHandle, project_id: i64, item_id: String) -> Result<TaskExecution, String> {
    pause_task_run_exec(&app, TaskRunArgs { project_id, item_id })
}

#[tauri::command]
pub fn resume_task_run(app: AppHandle, project_id: i64, item_id: String) -> Result<TaskExecution, String> {
    resume_task_run_exec(&app, TaskRunArgs { project_id, item_id })
}

#[tauri::command]
pub fn set_stage_review_gate(
    app: AppHandle,
    project_id: i64,
    stage_id: String,
    enabled: bool,
) -> Result<BacklogItem, String> {
    set_stage_review_gate_exec(&app, StageReviewGateArgs { project_id, stage_id, enabled })
}

#[tauri::command]
pub fn list_pending_decisions(app: AppHandle, project_id: Option<i64>) -> Result<Vec<VokiaEvent>, String> {
    list_pending_decisions_exec(&app, PendingDecisionsArgs { project_id })
}

#[tauri::command]
pub fn list_answered_decisions(app: AppHandle, project_id: Option<i64>) -> Result<Vec<StoredDecision>, String> {
    list_answered_decisions_exec(&app, PendingDecisionsArgs { project_id })
}

#[tauri::command]
pub fn list_item_artifacts(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    execution_id: Option<i64>,
) -> Result<Vec<LinkedArtifact>, String> {
    list_item_artifacts_exec(&app, TaskCardArgs { project_id, item_id, execution_id })
}
