use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::projects::list_projects_exec;
use crate::providers::ProviderRegistry;
use crate::pty::initial_context::projects_context;
use crate::pty::{PtySessionInfo, PtySpawnRequest};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyListArgs {
    #[serde(default)]
    pub include_replay: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyWriteArgs {
    pub id: String,
    pub data: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyResizeArgs {
    pub id: String,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyKillArgs {
    pub id: String,
}

pub fn pty_spawn_exec(app: &AppHandle, args: PtySpawnRequest) -> Result<PtySessionInfo, String> {
    let state = app.state::<AppState>();
    let providers = app.state::<ProviderRegistry>();
    let projects = list_projects_exec(app)
        .map_err(|error| format!("Falha ao listar projetos para o contexto do terminal: {error}"))?;
    let context = projects_context(&projects);
    state.pty.spawn(app, &providers, args, context.as_deref())
}

pub fn pty_list_exec(app: &AppHandle, args: PtyListArgs) -> Vec<PtySessionInfo> {
    app.state::<AppState>().pty.list(args.include_replay)
}

pub fn pty_write_exec(app: &AppHandle, args: PtyWriteArgs) -> Result<(), String> {
    app.state::<AppState>().pty.write(&args.id, &args.data)
}

pub fn pty_resize_exec(app: &AppHandle, args: PtyResizeArgs) -> Result<(), String> {
    app.state::<AppState>()
        .pty
        .resize(&args.id, args.cols, args.rows)
}

pub fn pty_kill_exec(app: &AppHandle, args: PtyKillArgs) -> Result<(), String> {
    app.state::<AppState>().pty.kill(&args.id)
}

#[tauri::command]
pub fn pty_spawn(app: AppHandle, args: PtySpawnRequest) -> Result<PtySessionInfo, String> {
    pty_spawn_exec(&app, args)
}

#[tauri::command]
pub fn pty_list(app: AppHandle, include_replay: Option<bool>) -> Vec<PtySessionInfo> {
    pty_list_exec(
        &app,
        PtyListArgs {
            include_replay: include_replay.unwrap_or(false),
        },
    )
}

#[tauri::command]
pub fn pty_write(app: AppHandle, id: String, data: String) -> Result<(), String> {
    pty_write_exec(&app, PtyWriteArgs { id, data })
}

#[tauri::command]
pub fn pty_resize(app: AppHandle, id: String, cols: u16, rows: u16) -> Result<(), String> {
    pty_resize_exec(&app, PtyResizeArgs { id, cols, rows })
}

#[tauri::command]
pub fn pty_kill(app: AppHandle, id: String) -> Result<(), String> {
    pty_kill_exec(&app, PtyKillArgs { id })
}
