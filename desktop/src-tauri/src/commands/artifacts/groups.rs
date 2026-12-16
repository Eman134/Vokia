use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::shared::{notify_artifacts_changed, ListArtifactsArgs};
use crate::db::{ArtifactGroup, ArtifactGroupPatch, DbState, NewArtifactGroup};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArtifactGroupRefArgs {
    pub project_id: i64,
    pub id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateArtifactGroupArgs {
    pub project_id: i64,
    #[serde(flatten)]
    pub group: NewArtifactGroup,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateArtifactGroupArgs {
    pub project_id: i64,
    pub id: String,
    #[serde(flatten)]
    pub patch: ArtifactGroupPatch,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssignArtifactsGroupArgs {
    pub project_id: i64,
    pub artifact_ids: Vec<String>,
    pub group_id: Option<String>,
}

pub(crate) fn list_artifact_groups_exec(
    app: &AppHandle,
    args: ListArtifactsArgs,
) -> Result<Vec<ArtifactGroup>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_artifact_groups(args.project_id)
        .map_err(|error| error.to_string())
}

pub(crate) fn create_artifact_group_exec(
    app: &AppHandle,
    args: CreateArtifactGroupArgs,
) -> Result<ArtifactGroup, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let created = db
        .create_artifact_group(args.project_id, args.group)
        .map_err(|error| error.to_string())?;
    notify_artifacts_changed(app, args.project_id);
    Ok(created)
}

pub(crate) fn update_artifact_group_exec(
    app: &AppHandle,
    args: UpdateArtifactGroupArgs,
) -> Result<ArtifactGroup, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let updated = db
        .update_artifact_group(args.project_id, &args.id, args.patch)
        .map_err(|error| error.to_string())?;
    notify_artifacts_changed(app, args.project_id);
    Ok(updated)
}

pub(crate) fn delete_artifact_group_exec(
    app: &AppHandle,
    args: ArtifactGroupRefArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.delete_artifact_group(args.project_id, &args.id)
        .map_err(|error| error.to_string())?;
    notify_artifacts_changed(app, args.project_id);
    Ok(())
}

pub(crate) fn assign_artifacts_group_exec(
    app: &AppHandle,
    args: AssignArtifactsGroupArgs,
) -> Result<usize, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let updated = db
        .assign_artifacts_group(
            args.project_id,
            &args.artifact_ids,
            args.group_id.as_deref(),
        )
        .map_err(|error| error.to_string())?;
    notify_artifacts_changed(app, args.project_id);
    Ok(updated)
}

#[tauri::command]
pub fn list_artifact_groups(app: AppHandle, project_id: i64) -> Result<Vec<ArtifactGroup>, String> {
    list_artifact_groups_exec(&app, ListArtifactsArgs { project_id })
}

#[tauri::command]
pub fn create_artifact_group(
    app: AppHandle,
    project_id: i64,
    group: NewArtifactGroup,
) -> Result<ArtifactGroup, String> {
    create_artifact_group_exec(&app, CreateArtifactGroupArgs { project_id, group })
}

#[tauri::command]
pub fn update_artifact_group(
    app: AppHandle,
    project_id: i64,
    id: String,
    patch: ArtifactGroupPatch,
) -> Result<ArtifactGroup, String> {
    update_artifact_group_exec(
        &app,
        UpdateArtifactGroupArgs {
            project_id,
            id,
            patch,
        },
    )
}

#[tauri::command]
pub fn delete_artifact_group(app: AppHandle, project_id: i64, id: String) -> Result<(), String> {
    delete_artifact_group_exec(&app, ArtifactGroupRefArgs { project_id, id })
}

#[tauri::command]
pub fn assign_artifacts_group(
    app: AppHandle,
    project_id: i64,
    artifact_ids: Vec<String>,
    group_id: Option<String>,
) -> Result<usize, String> {
    assign_artifacts_group_exec(
        &app,
        AssignArtifactsGroupArgs {
            project_id,
            artifact_ids,
            group_id,
        },
    )
}
