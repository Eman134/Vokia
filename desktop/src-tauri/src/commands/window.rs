use tauri::AppHandle;

#[tauri::command]
pub fn hide_main_window(app: AppHandle) -> Result<(), String> {
    crate::shell::hide_main_window(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    crate::shell::quit_app(&app);
}
