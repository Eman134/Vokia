use std::error::Error;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::menu::MenuEvent;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager};

use super::attention::refresh_tray_badge;
use super::tray_action::TrayAction;
use super::tray_menu::build_tray_menu;
use super::window::{report_window_error, show_main_window, MAIN_WINDOW_LABEL};
use crate::i18n::{self, Locale};

pub(crate) const MAIN_TRAY_ID: &str = "main-tray";
const TRAY_ACTION_EVENT: &str = "tray:action";
const TRAY_TOOLTIP: &str = if cfg!(debug_assertions) {
    "Vokia (dev)"
} else {
    "Vokia"
};
const QUIT_EXIT_CODE: i32 = 0;

static TRAY_VISIBLE: AtomicBool = AtomicBool::new(false);

pub(crate) fn setup_tray(app: &App) -> Result<(), Box<dyn Error>> {
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or("Ícone padrão da Vokia não encontrado; a bandeja não pode ser criada.")?;
    let menu = build_tray_menu(app.handle()).map_err(tray_error)?;
    let tray = TrayIconBuilder::with_id(MAIN_TRAY_ID)
        .icon(icon)
        .tooltip(TRAY_TOOLTIP)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(handle_tray_menu)
        .on_tray_icon_event(handle_tray_event)
        .build(app)
        .map_err(tray_error)?;
    tray.set_visible(false).map_err(tray_error)?;
    Ok(())
}

/// O ícone da bandeja só existe enquanto a janela não está na tela (minimizada ou escondida).
pub(super) fn sync_tray_visibility(app: &AppHandle) -> tauri::Result<()> {
    let (Some(window), Some(tray)) = (
        app.get_webview_window(MAIN_WINDOW_LABEL),
        app.tray_by_id(MAIN_TRAY_ID),
    ) else {
        return Ok(());
    };
    let visible = window.is_minimized()? || !window.is_visible()?;
    if TRAY_VISIBLE.swap(visible, Ordering::SeqCst) == visible {
        return Ok(());
    }
    tray.set_visible(visible)?;
    if visible {
        refresh_tray_menu(app)?;
        // Trocas de ícone com a bandeja escondida são descartadas pelo sistema.
        refresh_tray_badge(app);
    }
    Ok(())
}

fn tray_error(error: tauri::Error) -> String {
    i18n::format(Locale::default(), "shell.trayIconFailed", &[("detail", &error.to_string())])
}

fn refresh_tray_menu(app: &AppHandle) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) else {
        return Ok(());
    };
    tray.set_menu(Some(build_tray_menu(app)?))
}

fn handle_tray_menu(app: &AppHandle, event: MenuEvent) {
    match TrayAction::from_menu_id(event.id.as_ref()) {
        Some(TrayAction::Open) => report_window_error(show_main_window(app)),
        Some(TrayAction::Quit) => app.exit(QUIT_EXIT_CODE),
        // Trocar o modo acordado não exige trazer a janela de volta.
        Some(action @ TrayAction::Awake { .. }) => report_window_error(app.emit(TRAY_ACTION_EVENT, action)),
        Some(action) => {
            report_window_error(show_main_window(app));
            report_window_error(app.emit(TRAY_ACTION_EVENT, action));
        }
        None => {}
    }
}

fn handle_tray_event(tray: &TrayIcon, event: TrayIconEvent) {
    match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } => report_window_error(show_main_window(tray.app_handle())),
        // O menu nativo não avisa antes de abrir; o hover é o último momento para atualizá-lo.
        TrayIconEvent::Enter { .. } => report_window_error(refresh_tray_menu(tray.app_handle())),
        _ => {}
    }
}
