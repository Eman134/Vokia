use serde::Deserialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::i18n::locale_from_app;
use crate::pty::OutputScreen;
use crate::state::AppState;

// Todos os comandos daqui servem a um painel com `Channel` próprio: não há o que um agente ou a CLI façam com eles.

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputPaneArgs {
    id: String,
    channel_id: u32,
}

#[tauri::command]
pub fn pty_attach_output(
    window: WebviewWindow,
    id: String,
    visible: bool,
    channel: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    let app = window.app_handle().clone();
    let screen = OutputScreen { window: window.label().to_string(), channel_id: channel.id(), visible };
    let label = window.label().to_string();
    let sink_app = app.clone();
    app.state::<AppState>().pty.attach_output(locale_from_app(&app), &id, screen, move |bytes| {
        // O canal aceita envios para uma janela já fechada e guarda os lotes que ninguém vai buscar.
        sink_app.get_webview_window(&label).is_some() && channel.send(InvokeResponseBody::Raw(bytes)).is_ok()
    })
}

#[tauri::command]
pub fn pty_detach_output(app: AppHandle, pane: OutputPaneArgs) {
    app.state::<AppState>().pty.detach_output(&pane.id, pane.channel_id);
}

#[tauri::command]
pub fn pty_set_output_visible(app: AppHandle, pane: OutputPaneArgs, visible: bool) {
    app.state::<AppState>().pty.set_output_visible(&pane.id, pane.channel_id, visible);
}

#[tauri::command]
pub fn pty_ack_output(app: AppHandle, pane: OutputPaneArgs, bytes: usize) {
    app.state::<AppState>().pty.ack_output(&pane.id, pane.channel_id, bytes);
}
