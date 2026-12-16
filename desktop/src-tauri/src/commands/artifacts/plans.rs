use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::commands::backlog::notify_backlog_changed;
use crate::db::{Artifact, BacklogItem, DbState};
use crate::orchestrator::publish_plan_stage_change;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateItemPlanArgs {
    pub project_id: i64,
    pub item_id: String,
    pub proposal: String,
    pub expected_updated_at: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportPlanArgs {
    pub project_id: i64,
    pub title: String,
    pub proposal: String,
    pub author: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetArtifactCriterionArgs {
    pub project_id: i64,
    pub artifact_id: String,
    pub criterion_id: String,
    pub done: bool,
}

pub(crate) fn update_item_plan_exec(
    app: &AppHandle,
    args: UpdateItemPlanArgs,
) -> Result<Artifact, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let artifact = db
        .update_item_plan(
            args.project_id,
            &args.item_id,
            &args.proposal,
            args.expected_updated_at,
        )
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(artifact)
}

pub(crate) fn import_plan_exec(
    app: &AppHandle,
    args: ImportPlanArgs,
) -> Result<BacklogItem, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let item = db
        .import_plan(
            args.project_id,
            &args.title,
            &args.proposal,
            args.author.as_deref(),
        )
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(item)
}

pub(crate) fn set_artifact_criterion_exec(
    app: &AppHandle,
    args: SetArtifactCriterionArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let stage = db
        .set_artifact_criterion(
            args.project_id,
            &args.artifact_id,
            &args.criterion_id,
            args.done,
        )
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    if let Some(stage_id) = stage {
        let _ = publish_plan_stage_change(app, args.project_id, &stage_id);
    }
    Ok(())
}

#[tauri::command]
pub fn update_item_plan(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    proposal: String,
    expected_updated_at: Option<i64>,
) -> Result<Artifact, String> {
    update_item_plan_exec(
        &app,
        UpdateItemPlanArgs {
            project_id,
            item_id,
            proposal,
            expected_updated_at,
        },
    )
}

#[tauri::command]
pub fn import_plan(
    app: AppHandle,
    project_id: i64,
    title: String,
    proposal: String,
    author: Option<String>,
) -> Result<BacklogItem, String> {
    import_plan_exec(
        &app,
        ImportPlanArgs {
            project_id,
            title,
            proposal,
            author,
        },
    )
}

#[tauri::command]
pub fn set_artifact_criterion(
    app: AppHandle,
    project_id: i64,
    artifact_id: String,
    criterion_id: String,
    done: bool,
) -> Result<(), String> {
    set_artifact_criterion_exec(
        &app,
        SetArtifactCriterionArgs {
            project_id,
            artifact_id,
            criterion_id,
            done,
        },
    )
}
