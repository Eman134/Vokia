use tauri::AppHandle;

use super::file_content::WorkspaceFileContent;
use super::file_ops::{
    delete_workspace_file_exec, open_workspace_file_exec, reveal_workspace_file_exec, write_workspace_file_exec, WriteWorkspaceFileArgs,
};
use super::file_read::{read_workspace_file_exec, ReadWorkspaceFileArgs};
use super::listing::{list_workspace_dir_exec, ListWorkspaceDirArgs, WorkspaceDirEntry};
use super::search::{search_workspace_files_exec, SearchWorkspaceFilesArgs, WorkspaceSearchMatch};
use super::status::{workspace_git_status_exec, WorkspaceGitStatus, WorkspaceGitStatusArgs};

#[tauri::command]
pub fn list_workspace_dir(
    app: AppHandle,
    args: ListWorkspaceDirArgs,
) -> Result<Vec<WorkspaceDirEntry>, String> {
    list_workspace_dir_exec(&app, args)
}

#[tauri::command]
pub async fn workspace_git_status(
    app: AppHandle,
    args: WorkspaceGitStatusArgs,
) -> Result<WorkspaceGitStatus, String> {
    workspace_git_status_exec(&app, args).await
}

#[tauri::command]
pub async fn read_workspace_file(
    app: AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<WorkspaceFileContent, String> {
    read_workspace_file_exec(&app, args).await
}

#[tauri::command]
pub fn write_workspace_file(
    app: AppHandle,
    args: WriteWorkspaceFileArgs,
) -> Result<(), String> {
    write_workspace_file_exec(&app, args)
}

#[tauri::command]
pub fn delete_workspace_file(
    app: AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<(), String> {
    delete_workspace_file_exec(&app, args)
}

#[tauri::command]
pub fn open_workspace_file(
    app: AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<(), String> {
    open_workspace_file_exec(&app, args)
}

#[tauri::command]
pub fn reveal_workspace_file(
    app: AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<(), String> {
    reveal_workspace_file_exec(&app, args)
}

#[tauri::command]
pub async fn search_workspace_files(
    app: AppHandle,
    args: SearchWorkspaceFilesArgs,
) -> Result<Vec<WorkspaceSearchMatch>, String> {
    search_workspace_files_exec(&app, args).await
}
