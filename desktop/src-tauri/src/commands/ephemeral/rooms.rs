use std::path::PathBuf;

use tauri::{AppHandle, Manager, State};

use crate::db::{
    DbState, EphemeralMember, EphemeralMessage, EphemeralRoom, NewEphemeralRoom,
    PromoteEphemeralResult,
};
use crate::orchestrator::ephemeral_turn::{
    clear_ephemeral_sessions, stop_ephemeral_turn as stop_runtime_turn,
};

#[tauri::command]
pub fn list_ephemeral_rooms(db: State<'_, DbState>) -> Result<Vec<EphemeralRoom>, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.list_ephemeral_rooms().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_ephemeral_room(
    db: State<'_, DbState>,
    draft: NewEphemeralRoom,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.create_ephemeral_room(&draft).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_ephemeral_room(
    db: State<'_, DbState>,
    room_id: String,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.save_ephemeral_room(&room_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_ephemeral_room_temporary(
    db: State<'_, DbState>,
    room_id: String,
    is_temporary: bool,
    auto_cleanup_hours: Option<i64>,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.set_ephemeral_room_temporary(&room_id, is_temporary, auto_cleanup_hours)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_ephemeral_room_model(
    db: State<'_, DbState>,
    room_id: String,
    provider_id: Option<String>,
    model: Option<String>,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.update_ephemeral_room_model(&room_id, provider_id.as_deref(), model.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_ephemeral_room_members(
    db: State<'_, DbState>,
    room_id: String,
    kind: String,
    members: Vec<EphemeralMember>,
    provider_id: Option<String>,
    model: Option<String>,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.update_ephemeral_room_members(
        &room_id,
        &kind,
        &members,
        provider_id.as_deref(),
        model.as_deref(),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_ephemeral_room_project(
    db: State<'_, DbState>,
    room_id: String,
    project_id: Option<i64>,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.update_ephemeral_room_project(&room_id, project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn rename_ephemeral_room(
    db: State<'_, DbState>,
    room_id: String,
    title: String,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.rename_ephemeral_room(&room_id, &title)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_ephemeral_messages(
    db: State<'_, DbState>,
    room_id: String,
    limit: Option<i64>,
) -> Result<Vec<EphemeralMessage>, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.list_ephemeral_messages(&room_id, limit.unwrap_or(200))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn append_ephemeral_message(
    db: State<'_, DbState>,
    room_id: String,
    from_agent: String,
    to_agent: String,
    text: String,
) -> Result<EphemeralMessage, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.append_ephemeral_message(&room_id, &from_agent, &to_agent, &text, None, None)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn stop_ephemeral_turn(room_id: String) -> bool {
    stop_runtime_turn(&room_id)
}

pub(super) fn scratch_dir_for(app: &AppHandle, room_id: &str) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("vokia"))
        .join("ephemeral")
        .join(room_id)
}

#[tauri::command]
pub fn discard_ephemeral_room(
    app: AppHandle,
    db: State<'_, DbState>,
    room_id: String,
) -> Result<bool, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    let removed = db.discard_ephemeral_room(&room_id).map_err(|e| e.to_string())?;
    if removed {
        clear_ephemeral_sessions(&app, &room_id);
        let scratch_dir = scratch_dir_for(&app, &room_id);
        let _ = std::fs::remove_dir_all(scratch_dir);
    }
    Ok(removed)
}

#[tauri::command]
pub fn clear_ephemeral_messages(
    app: AppHandle,
    db: State<'_, DbState>,
    room_id: String,
) -> Result<(), String> {
    let db = db.require().map_err(|e| e.to_string())?;
    clear_ephemeral_sessions(&app, &room_id);
    db.clear_ephemeral_messages(&room_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn promote_ephemeral_room(
    app: AppHandle,
    db: State<'_, DbState>,
    room_id: String,
    target_project_id: i64,
    mode: String,
    name: String,
) -> Result<PromoteEphemeralResult, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    let result = db
        .promote_ephemeral_room(&room_id, target_project_id, &mode, &name)
        .map_err(|e| e.to_string())?;
    clear_ephemeral_sessions(&app, &room_id);
    let scratch_dir = scratch_dir_for(&app, &room_id);
    let _ = std::fs::remove_dir_all(scratch_dir);
    if result.item_id.is_some() {
        let _ = crate::orchestrator::emit_backlog_changed(&app, result.project_id);
    }
    Ok(result)
}
