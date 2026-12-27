use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::{DbState, EphemeralRoomError};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetEphemeralRoomErrorArgs {
    pub room_id: String,
    #[serde(default)]
    pub message: Option<String>,
}

pub fn set_ephemeral_room_error_exec(app: &AppHandle, args: SetEphemeralRoomErrorArgs) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.set_ephemeral_room_error(&args.room_id, args.message.as_deref()).map_err(|error| error.to_string())
}

pub fn list_ephemeral_room_errors_exec(app: &AppHandle) -> Result<Vec<EphemeralRoomError>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_ephemeral_room_errors().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn set_ephemeral_room_error(app: AppHandle, room_id: String, message: Option<String>) -> Result<(), String> {
    set_ephemeral_room_error_exec(&app, SetEphemeralRoomErrorArgs { room_id, message })
}

#[tauri::command]
pub fn list_ephemeral_room_errors(app: AppHandle) -> Result<Vec<EphemeralRoomError>, String> {
    list_ephemeral_room_errors_exec(&app)
}

// O turno vale mesmo sem o aviso gravado: a falha só vai para o log.
pub(super) fn record_turn_error(app: &AppHandle, room_id: &str, error: Option<&str>) {
    let args = SetEphemeralRoomErrorArgs { room_id: room_id.to_string(), message: error.map(str::to_string) };
    if let Err(failure) = set_ephemeral_room_error_exec(app, args) {
        crate::diagnostics::log_warn!("Não foi possível gravar o erro da thread {room_id}: {failure}");
    }
}
