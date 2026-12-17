use std::fs;
use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, Emitter};

use crate::commands::artifacts::spawn_os_open;
use crate::i18n;

use super::access::WorkspaceRoot;
use super::file_read::ReadWorkspaceFileArgs;

pub(crate) const WORKSPACE_TREE_CHANGED_EVENT: &str = "workspace:tree-changed";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WriteWorkspaceFileArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    pub relative_path: String,
    pub content: String,
}

pub(crate) fn write_workspace_file_exec(app: &AppHandle, args: WriteWorkspaceFileArgs) -> Result<(), String> {
    let root = WorkspaceRoot::authorize(app, args.project_id, args.root_path.as_deref())?;
    let target = root.existing(&root.join(Some(&args.relative_path))?)?;
    fs::write(&target, args.content.as_bytes()).map_err(|error| error.to_string())?;
    let _ = app.emit(WORKSPACE_TREE_CHANGED_EVENT, ());
    Ok(())
}

pub(crate) fn delete_workspace_file_exec(app: &AppHandle, args: ReadWorkspaceFileArgs) -> Result<(), String> {
    let root = WorkspaceRoot::authorize(app, args.project_id, args.root_path.as_deref())?;
    let target = root.existing(&root.join(Some(&args.relative_path))?)?;
    if !target.is_file() {
        return Err(i18n::text(root.locale, "commands.workspaceTree.notAFile").to_string());
    }
    fs::remove_file(&target).map_err(|error| error.to_string())?;
    let _ = app.emit(WORKSPACE_TREE_CHANGED_EVENT, ());
    Ok(())
}

pub(crate) fn open_workspace_file_exec(app: &AppHandle, args: ReadWorkspaceFileArgs) -> Result<(), String> {
    spawn_os_open(&existing_target(app, &args)?, false)
}

pub(crate) fn reveal_workspace_file_exec(app: &AppHandle, args: ReadWorkspaceFileArgs) -> Result<(), String> {
    spawn_os_open(&existing_target(app, &args)?, true)
}

fn existing_target(app: &AppHandle, args: &ReadWorkspaceFileArgs) -> Result<PathBuf, String> {
    let root = WorkspaceRoot::authorize(app, args.project_id, args.root_path.as_deref())?;
    root.existing(&root.join(Some(&args.relative_path))?)
}
