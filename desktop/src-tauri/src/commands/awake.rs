use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetAwakeArgs {
    pub active: bool,
}

pub(crate) fn set_awake_assertion_exec(app: &AppHandle, args: SetAwakeArgs) -> Result<bool, String> {
    let state = app.state::<AppState>();
    state.awake.set_active(args.active)?;
    Ok(state.awake.is_active())
}

#[tauri::command]
pub(crate) fn set_awake_assertion(app: AppHandle, active: bool) -> Result<bool, String> {
    set_awake_assertion_exec(&app, SetAwakeArgs { active })
}
