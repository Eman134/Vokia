use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::shared::stop_project_work;
use crate::commands::attachments;
use crate::db::{DbError, DbState, Project};
use crate::orchestrator;
use crate::projects::{
    self, FolderInfo, GithubRepoInfo, NewProjectInput, ProjectEdit, ProjectError, ProjectPatch,
};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SelectProjectArgs {
    pub id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InspectFolderArgs {
    pub path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InspectGithubRepoArgs {
    pub repo: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateProjectArgs {
    pub input: NewProjectInput,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateProjectArgs {
    pub id: i64,
    pub input: ProjectEdit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateProjectPatchArgs {
    pub id: i64,
    #[serde(default)]
    pub input: Option<ProjectPatch>,
    #[serde(flatten)]
    pub flat: ProjectPatch,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PinProjectArgs {
    pub id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeleteProjectArgs {
    pub id: i64,
}

pub(crate) fn list_projects_exec(app: &AppHandle) -> Result<Vec<Project>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_projects().map_err(|error| error.to_string())
}

pub(crate) fn select_project_exec(app: &AppHandle, args: SelectProjectArgs) -> Result<(), String> {
    let id = args.id;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let previous = match db.selected_project() {
        Ok(project) => Some(project.id),
        Err(DbError::NoSelectedProject) => None,
        Err(error) => return Err(error.to_string()),
    };
    db.select_project(id).map_err(|error| error.to_string())?;
    if previous != Some(id) {
        orchestrator::schedule_preload(app.clone(), id);
    }
    if let Some(previous) = previous.filter(|previous| *previous != id) {
        release_previous_project(app, previous);
    }
    Ok(())
}

// Fechar espera a mensagem em andamento do projeto anterior; a troca de seleção não deve esperar junto.
fn release_previous_project(app: &AppHandle, previous: i64) {
    app.state::<AppState>().permissions.deny_project(previous);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let app_state = handle.state::<AppState>();
        app_state.sessions.close_project(previous).await;
        orchestrator::reconcile_waiting(&handle, &app_state, previous);
    });
}

pub(crate) async fn inspect_folder_exec(
    args: InspectFolderArgs,
) -> Result<FolderInfo, ProjectError> {
    projects::inspect_folder(&args.path).await
}

pub(crate) async fn inspect_github_repo_exec(
    args: InspectGithubRepoArgs,
) -> Result<GithubRepoInfo, ProjectError> {
    projects::inspect_github_repo(&args.repo).await
}

pub(crate) async fn create_project_exec(
    app: &AppHandle,
    args: CreateProjectArgs,
) -> Result<Project, ProjectError> {
    let state = app.state::<DbState>();
    let db = state.require()?;
    let project = projects::create_project(db, args.input).await?;
    let trimmed = project.path.trim();
    if !trimmed.is_empty() {
        let _ = app.asset_protocol_scope().allow_directory(trimmed, true);
    }
    let _ = tauri::Emitter::emit(
        app,
        crate::events::EVENT_NAME,
        crate::events::VokiaEvent::ProjectsChanged,
    );
    Ok(project)
}

pub(crate) fn update_project_exec(
    app: &AppHandle,
    args: UpdateProjectArgs,
) -> Result<Project, ProjectError> {
    let state = app.state::<DbState>();
    let db = state.require()?;
    projects::update_project(db, args.id, args.input)
}

pub(crate) fn patch_project_exec(
    app: &AppHandle,
    args: UpdateProjectPatchArgs,
) -> Result<Project, ProjectError> {
    let state = app.state::<DbState>();
    let db = state.require()?;
    let patch = args.input.unwrap_or(args.flat);
    projects::patch_project(db, args.id, patch)
}

pub(crate) fn pin_project_exec(app: &AppHandle, args: PinProjectArgs) -> Result<(), ProjectError> {
    let state = app.state::<DbState>();
    let db = state.require()?;
    projects::pin_project(db, args.id)
}

pub(crate) async fn delete_project_exec(
    app: &AppHandle,
    args: DeleteProjectArgs,
) -> Result<(), ProjectError> {
    let state = app.state::<DbState>();
    let db = state.require()?;
    let app_state = app.state::<AppState>();
    if orchestrator::has_flow(&app_state, Some(args.id))? {
        return Err(DbError::ProjectBusy.into());
    }
    stop_project_work(&app_state, args.id).await;
    db.delete_project(args.id)?;
    attachments::purge_project_files(app, db, args.id);
    orchestrator::forget_project(&app_state, args.id);
    Ok(())
}

#[tauri::command]
pub fn list_projects(app: AppHandle) -> Result<Vec<Project>, String> {
    list_projects_exec(&app)
}

#[tauri::command]
pub fn select_project(app: AppHandle, id: i64) -> Result<(), String> {
    select_project_exec(&app, SelectProjectArgs { id })
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Option<String> {
    projects::pick_folder(&app)
}

#[tauri::command]
pub async fn inspect_folder(path: String) -> Result<FolderInfo, ProjectError> {
    inspect_folder_exec(InspectFolderArgs { path }).await
}

#[tauri::command]
pub async fn inspect_github_repo(repo: String) -> Result<GithubRepoInfo, ProjectError> {
    inspect_github_repo_exec(InspectGithubRepoArgs { repo }).await
}

#[tauri::command]
pub async fn create_project(
    app: AppHandle,
    input: NewProjectInput,
) -> Result<Project, ProjectError> {
    create_project_exec(&app, CreateProjectArgs { input }).await
}

#[tauri::command]
pub fn update_project(
    app: AppHandle,
    id: i64,
    input: ProjectEdit,
) -> Result<Project, ProjectError> {
    update_project_exec(&app, UpdateProjectArgs { id, input })
}

#[tauri::command]
pub fn pin_project(app: AppHandle, id: Option<i64>) -> Result<(), ProjectError> {
    pin_project_exec(&app, PinProjectArgs { id })
}

#[tauri::command]
pub async fn delete_project(app: AppHandle, id: i64) -> Result<(), ProjectError> {
    delete_project_exec(&app, DeleteProjectArgs { id }).await
}
