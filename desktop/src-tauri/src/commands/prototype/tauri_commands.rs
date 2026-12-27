use serde_json::Value;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::db::ArtifactDocument;

use super::archive::{
    prototype_export_zip_exec, prototype_import_zip_exec, PrototypeExportZipArgs, PrototypeImportZipArgs, PrototypeZipResult,
};
use super::assets::{prototype_put_asset_exec, PrototypeAssetsResult, PrototypePutAssetArgs};
use super::comments::{prototype_comment_exec, PrototypeCommentArgs, PrototypeCommentsResult};
use super::edit::{
    prototype_delete_frame_exec, prototype_edit_layers_exec, prototype_put_frame_exec, PrototypeDeleteFrameArgs,
    PrototypeEditLayersArgs, PrototypeFrameResult as PrototypePutFrameOutput, PrototypeLayerOp, PrototypePutFrameArgs,
};
use super::export::{prototype_export_exec, PrototypeExportArgs, PrototypeExportResult};
use super::inspect::{prototype_submit_inspection_exec, PrototypeSubmitInspectionArgs};
use super::layers::{
    prototype_find_layers_exec, prototype_read_layers_exec, PrototypeFindLayersArgs, PrototypeLayerMatch,
    PrototypeReadLayersArgs, PrototypeReadResult,
};
use super::patch::{prototype_undo_turn_exec, PrototypeUndoResult, PrototypeUndoTurnArgs};
use super::turns::{prototype_turns_exec, PrototypeTurn, PrototypeTurnsArgs};

const ZIP_FILTER_NAME: &str = "ZIP";
const ZIP_EXTENSIONS: [&str; 1] = ["zip"];

#[tauri::command]
pub fn prototype_read_layers(
    app: AppHandle,
    project_id: i64,
    id: String,
    frame_id: Option<String>,
) -> Result<PrototypeReadResult, String> {
    prototype_read_layers_exec(&app, PrototypeReadLayersArgs { project_id, id, frame_id })
}

#[tauri::command]
pub fn prototype_find_layers(
    app: AppHandle,
    project_id: i64,
    id: String,
    frame_id: Option<String>,
    text: Option<String>,
    name: Option<String>,
    tag: Option<String>,
) -> Result<Vec<PrototypeLayerMatch>, String> {
    prototype_find_layers_exec(&app, PrototypeFindLayersArgs { project_id, id, frame_id, text, name, tag })
}

#[tauri::command]
pub fn prototype_edit_layers(
    app: AppHandle,
    project_id: i64,
    id: String,
    frame_id: String,
    operations: Vec<PrototypeLayerOp>,
    author: Option<String>,
    label: Option<String>,
) -> Result<ArtifactDocument, String> {
    prototype_edit_layers_exec(
        &app,
        PrototypeEditLayersArgs { project_id, id, frame_id, operations, author, label },
    )
}

#[tauri::command]
pub fn prototype_put_frame(
    app: AppHandle,
    project_id: i64,
    id: String,
    frame_id: String,
    title: String,
    width: Option<i32>,
    height: Option<i32>,
    x: Option<i32>,
    y: Option<i32>,
    html: Option<String>,
    device: Option<String>,
) -> Result<PrototypePutFrameOutput, String> {
    prototype_put_frame_exec(
        &app,
        PrototypePutFrameArgs { project_id, id, frame_id, title, width, height, x, y, html, device, focus: None, author: None },
    )
}

#[tauri::command]
pub fn prototype_delete_frame(
    app: AppHandle,
    project_id: i64,
    id: String,
    frame_id: String,
) -> Result<ArtifactDocument, String> {
    prototype_delete_frame_exec(&app, PrototypeDeleteFrameArgs { project_id, id, frame_id })
}

#[tauri::command]
pub fn prototype_comment(
    app: AppHandle,
    project_id: i64,
    id: String,
    action: String,
    frame_id: Option<String>,
    selector: Option<String>,
    text: Option<String>,
    comment_id: Option<String>,
) -> Result<PrototypeCommentsResult, String> {
    prototype_comment_exec(
        &app,
        PrototypeCommentArgs { project_id, id, action, frame_id, selector, text, comment_id, author: None },
    )
}

#[tauri::command]
pub fn prototype_put_asset(
    app: AppHandle,
    project_id: i64,
    id: String,
    name: String,
    data_uri: Option<String>,
    remove: Option<bool>,
) -> Result<PrototypeAssetsResult, String> {
    prototype_put_asset_exec(
        &app,
        PrototypePutAssetArgs { project_id, id, name, data_uri, path: None, remove: remove.unwrap_or(false) },
    )
}

#[tauri::command]
pub fn prototype_export(
    app: AppHandle,
    project_id: i64,
    id: String,
    dir: Option<String>,
) -> Result<PrototypeExportResult, String> {
    prototype_export_exec(&app, PrototypeExportArgs { project_id, id, dir })
}

#[tauri::command]
pub async fn prototype_export_zip(app: AppHandle, project_id: i64, id: String, path: Option<String>) -> Result<PrototypeZipResult, String> {
    prototype_export_zip_exec(&app, PrototypeExportZipArgs { project_id, id, path })
}

#[tauri::command]
pub async fn prototype_import_zip(app: AppHandle, project_id: i64, path: String) -> Result<ArtifactDocument, String> {
    prototype_import_zip_exec(&app, PrototypeImportZipArgs { project_id, path })
}

// None quando o usuário cancela o diálogo.
#[tauri::command]
pub async fn pick_prototype_zip_target(app: AppHandle, suggested_name: String) -> Result<Option<String>, String> {
    let chosen = app.dialog().file().add_filter(ZIP_FILTER_NAME, &ZIP_EXTENSIONS).set_file_name(&suggested_name).blocking_save_file();
    chosen.map(|file| file.into_path().map(|path| path.to_string_lossy().into_owned())).transpose().map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn pick_prototype_zip(app: AppHandle) -> Result<Option<String>, String> {
    let chosen = app.dialog().file().add_filter(ZIP_FILTER_NAME, &ZIP_EXTENSIONS).blocking_pick_file();
    chosen.map(|file| file.into_path().map(|path| path.to_string_lossy().into_owned())).transpose().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn prototype_undo_turn(app: AppHandle, project_id: i64, id: String, agent: String) -> Result<PrototypeUndoResult, String> {
    prototype_undo_turn_exec(&app, PrototypeUndoTurnArgs { project_id, id, agent: Some(agent) })
}

#[tauri::command]
pub fn prototype_submit_inspection(app: AppHandle, request_id: String, report: Value) -> Result<(), String> {
    prototype_submit_inspection_exec(&app, PrototypeSubmitInspectionArgs { request_id, report })
}

#[tauri::command]
pub fn prototype_turns(app: AppHandle, project_id: i64, id: String) -> Result<Vec<PrototypeTurn>, String> {
    prototype_turns_exec(&app, PrototypeTurnsArgs { project_id, id })
}
