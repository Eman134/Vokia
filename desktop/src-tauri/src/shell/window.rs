use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent};

use super::attention::{clear_window_flash, refresh_window_attention_visuals};
use super::rest::{forget_window, sync_webview_rest};
use super::tray::sync_tray_visibility;
use crate::i18n::{self, Locale};

pub(crate) const MAIN_WINDOW_LABEL: &str = "main";
pub(crate) const CLOSE_REQUESTED_EVENT: &str = "app:close-requested";
const QUIT_EXIT_CODE: i32 = 0;

pub(crate) fn show_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window.show()?;
        window.unminimize()?;
        sync_webview_rest(&window);
        window.set_focus()?;
        refresh_window_attention_visuals(app);
        sync_tray_visibility(app)?;
    }
    Ok(())
}

pub(crate) fn hide_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window.hide()?;
        sync_webview_rest(&window);
        sync_tray_visibility(app)?;
    }
    Ok(())
}

pub(crate) fn quit_app(app: &AppHandle) {
    app.exit(QUIT_EXIT_CODE);
}

pub(crate) fn handle_second_instance(app: &AppHandle, _args: Vec<String>, _cwd: String) {
    report_window_error(show_main_window(app));
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        report_window_error(focus_over_foreground_thread(&window));
    }
}

#[cfg(windows)]
fn focus_over_foreground_thread(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    let foreground_thread =
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), std::ptr::null_mut()) };
    let current_thread = unsafe { GetCurrentThreadId() };
    let attached = unsafe { AttachThreadInput(current_thread, foreground_thread, ATTACH) } != 0;
    let result = window.set_focus();
    if attached {
        unsafe { AttachThreadInput(current_thread, foreground_thread, DETACH) };
    }
    result
}

#[cfg(not(windows))]
fn focus_over_foreground_thread(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    window.set_focus()
}

#[cfg(windows)]
const ATTACH: i32 = 1;
#[cfg(windows)]
const DETACH: i32 = 0;

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> *mut std::ffi::c_void;
    fn GetWindowThreadProcessId(hwnd: *mut std::ffi::c_void, process_id: *mut u32) -> u32;
    fn AttachThreadInput(attach: u32, attach_to: u32, attach_flag: i32) -> i32;
}

#[cfg(windows)]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}

pub(crate) fn handle_main_window_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::Resized(_) | WindowEvent::Focused(true) => {
            if let Some(webview) = window.app_handle().get_webview_window(window.label()) {
                sync_webview_rest(&webview);
            }
        }
        WindowEvent::Destroyed => forget_window(window.label()),
        _ => {}
    }
    if window.label() != MAIN_WINDOW_LABEL {
        return;
    }
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            if window.emit(CLOSE_REQUESTED_EVENT, ()).is_err() {
                report_window_error(hide_main_window(window.app_handle()));
            }
        }
        // Minimizar e restaurar só chegam como redimensionamento.
        WindowEvent::Resized(_) => report_window_error(sync_tray_visibility(window.app_handle())),
        WindowEvent::Focused(true) => {
            clear_window_flash(window);
            report_window_error(sync_tray_visibility(window.app_handle()));
            let _ = window.emit(
                crate::commands::workspace_tree::WORKSPACE_TREE_CHANGED_EVENT,
                (),
            );
        }
        _ => {}
    }
}

pub(crate) fn report_window_error(result: tauri::Result<()>) {
    if let Err(error) = result {
        crate::diagnostics::log_warn!("{}", i18n::format(Locale::default(), "shell.windowUpdateFailed", &[("detail", &error.to_string())]));
    }
}
