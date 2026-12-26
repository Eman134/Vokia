use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};

use super::projects::list_projects_exec;
use crate::providers::ProviderRegistry;
use crate::pty::initial_context::projects_context;
use crate::pty::{
    PtyRestoreWorkspaceResult, PtySessionInfo, PtySpawnRequest, PtyWorkspaceSnapshot,
    PtyWorkspaceState, PtyWorkspaceStateUpdate, PTY_SESSION_UPDATED_EVENT,
};
use crate::state::AppState;

#[derive(Deserialize, Default)]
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
pub struct PtyIdArgs {
    pub id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyResumeArgs {
    pub id: String,
    #[serde(default)]
    pub force: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtySetTitleArgs {
    pub id: String,
    pub title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyKeepAwakeArgs {
    pub id: String,
    pub keep_awake: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyReorderArgs {
    pub ordered_ids: Vec<String>,
}

fn build_projects_context(app: &AppHandle) -> Result<Option<String>, String> {
    let projects = list_projects_exec(app)
        .map_err(|error| format!("Falha ao listar projetos para o contexto do terminal: {error}"))?;
    Ok(projects_context(&projects))
}

pub fn pty_spawn_exec(app: &AppHandle, args: PtySpawnRequest) -> Result<PtySessionInfo, String> {
    let state = app.state::<AppState>();
    let providers = app.state::<ProviderRegistry>();
    let context = build_projects_context(app)?;
    state.pty.spawn(app, &providers, args, context.as_deref())
}

pub fn pty_list_exec(app: &AppHandle, args: PtyListArgs) -> Vec<PtySessionInfo> {
    app.state::<AppState>().pty.list(app, args.include_replay)
}

pub fn pty_load_workspace_exec(app: &AppHandle, args: PtyListArgs) -> PtyWorkspaceSnapshot {
    app.state::<AppState>()
        .pty
        .load_workspace(app, args.include_replay)
}

pub fn pty_restore_workspace_exec(app: &AppHandle) -> Result<PtyRestoreWorkspaceResult, String> {
    let state = app.state::<AppState>();
    let providers = app.state::<ProviderRegistry>();
    let context = build_projects_context(app)?;
    Ok(state
        .pty
        .restore_workspace(app, &providers, context.as_deref()))
}

pub fn pty_resume_exec(app: &AppHandle, args: PtyResumeArgs) -> Result<PtySessionInfo, String> {
    let state = app.state::<AppState>();
    let providers = app.state::<ProviderRegistry>();
    let context = build_projects_context(app)?;
    state
        .pty
        .resume_session(app, &providers, &args.id, context.as_deref(), args.force)
}

pub fn pty_save_workspace_state_exec(
    app: &AppHandle,
    args: PtyWorkspaceStateUpdate,
) -> Result<PtyWorkspaceState, String> {
    app.state::<AppState>().pty.save_workspace_state(app, args)
}

pub fn pty_set_session_title_exec(app: &AppHandle, args: PtySetTitleArgs) -> Result<(), String> {
    app.state::<AppState>()
        .pty
        .set_session_title(app, &args.id, &args.title)
}

pub fn pty_set_keep_awake_exec(app: &AppHandle, args: PtyKeepAwakeArgs) -> Result<PtySessionInfo, String> {
    app.state::<AppState>().pty.set_keep_awake(app, &args.id, args.keep_awake)
}

pub fn pty_reorder_sessions_exec(app: &AppHandle, args: PtyReorderArgs) -> Result<(), String> {
    app.state::<AppState>()
        .pty
        .reorder_sessions(app, &args.ordered_ids)
}

pub fn pty_write_exec(app: &AppHandle, args: PtyWriteArgs) -> Result<(), String> {
    match app.state::<AppState>().pty.hibernated_input_wakes(&args.id, &args.data) {
        Some(true) => {
            let awake = pty_resume_exec(app, PtyResumeArgs { id: args.id.clone(), force: false })?;
            let _ = app.emit(PTY_SESSION_UPDATED_EVENT, awake);
        }
        Some(false) => return Ok(()),
        None => {}
    }
    app.state::<AppState>().pty.write(crate::i18n::locale_from_app(app), &args.id, &args.data)
}

pub fn pty_resize_exec(app: &AppHandle, args: PtyResizeArgs) -> Result<(), String> {
    app.state::<AppState>()
        .pty
        .resize(app, &args.id, args.cols, args.rows)
}

pub fn pty_kill_exec(app: &AppHandle, args: PtyIdArgs) -> Result<(), String> {
    app.state::<AppState>().pty.kill(app, &args.id)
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
pub fn pty_load_workspace(
    app: AppHandle,
    include_replay: Option<bool>,
) -> PtyWorkspaceSnapshot {
    pty_load_workspace_exec(
        &app,
        PtyListArgs {
            include_replay: include_replay.unwrap_or(false),
        },
    )
}

#[tauri::command]
pub fn pty_restore_workspace(app: AppHandle) -> Result<PtyRestoreWorkspaceResult, String> {
    pty_restore_workspace_exec(&app)
}

#[tauri::command]
pub fn pty_resume(app: AppHandle, id: String, force: Option<bool>) -> Result<PtySessionInfo, String> {
    pty_resume_exec(&app, PtyResumeArgs { id, force: force.unwrap_or(false) })
}

#[tauri::command]
pub fn pty_save_workspace_state(
    app: AppHandle,
    state: PtyWorkspaceStateUpdate,
) -> Result<PtyWorkspaceState, String> {
    pty_save_workspace_state_exec(&app, state)
}

#[tauri::command]
pub fn pty_set_session_title(app: AppHandle, id: String, title: String) -> Result<(), String> {
    pty_set_session_title_exec(&app, PtySetTitleArgs { id, title })
}

#[tauri::command]
pub fn pty_set_keep_awake(app: AppHandle, id: String, keep_awake: bool) -> Result<PtySessionInfo, String> {
    pty_set_keep_awake_exec(&app, PtyKeepAwakeArgs { id, keep_awake })
}

#[tauri::command]
pub fn pty_reorder_sessions(app: AppHandle, ordered_ids: Vec<String>) -> Result<(), String> {
    pty_reorder_sessions_exec(&app, PtyReorderArgs { ordered_ids })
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
    pty_kill_exec(&app, PtyIdArgs { id })
}
