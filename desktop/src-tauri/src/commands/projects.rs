use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::attachments;
use crate::db::{DbError, DbState, HistoryPage, HistoryScope, PermissionRule, Project, ThreadSummary};
use crate::events::VokiaEvent;
use crate::orchestrator;
use crate::permissions::PermissionLevel;
use crate::projects::{
    self, FolderInfo, GithubRepoInfo, NewProjectInput, ProjectEdit, ProjectError,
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
pub(crate) struct PinProjectArgs {
    pub id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetPermissionLevelArgs {
    pub project_id: i64,
    pub level: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeleteProjectArgs {
    pub id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectIdArgs {
    pub project_id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeletePermissionRuleArgs {
    pub project_id: i64,
    pub tool: String,
    pub command: String,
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
        app.state::<AppState>().permissions.deny_project(previous);
        // Fechar espera a mensagem em andamento do projeto anterior; a troca de seleção não deve esperar junto.
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            let app_state = handle.state::<AppState>();
            app_state.sessions.close_project(previous).await;
            orchestrator::reconcile_waiting(&handle, &app_state, previous);
        });
    }
    Ok(())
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

pub(crate) fn pin_project_exec(app: &AppHandle, args: PinProjectArgs) -> Result<(), ProjectError> {
    let state = app.state::<DbState>();
    let db = state.require()?;
    projects::pin_project(db, args.id)
}

pub(crate) async fn set_permission_level_exec(
    app: &AppHandle,
    args: SetPermissionLevelArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let permission_level = PermissionLevel::parse(&args.level)
        .ok_or_else(|| DbError::InvalidPermissionLevel(args.level).to_string())?;
    let app_state = app.state::<AppState>();
    if orchestrator::has_flow(&app_state, Some(args.project_id))
        .map_err(|error| error.to_string())?
    {
        return Err(DbError::ProjectBusy.to_string());
    }
    db.set_permission_level(args.project_id, permission_level)
        .map_err(|error| error.to_string())?;
    stop_project_work(&app_state, args.project_id).await;
    Ok(())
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClearConversationArgs {
    pub project_id: i64,
    #[serde(default)]
    pub scope: Option<crate::db::ClearConversationScope>,
}

pub(crate) async fn clear_conversation_exec(
    app: &AppHandle,
    args: ClearConversationArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let app_state = app.state::<AppState>();
    let is_all = args
        .scope
        .as_ref()
        .and_then(|s| s.kind.as_deref())
        .is_none_or(|k| k == "all");
    if is_all
        && orchestrator::has_flow(&app_state, Some(args.project_id))
            .map_err(|error| error.to_string())?
    {
        return Err(DbError::ProjectBusy.to_string());
    }
    if is_all {
        stop_project_work(&app_state, args.project_id).await;
    }
    let review_snapshot = orchestrator::capture_review_snapshot(db, args.project_id);
    db.clear_messages_scoped(args.project_id, args.scope.as_ref())
        .map_err(|error| error.to_string())?;
    if !review_snapshot.messages.is_empty() || !review_snapshot.work_steps.is_empty() {
        orchestrator::schedule_memory_review(
            app,
            args.project_id,
            orchestrator::ReviewTrigger::ClearConversation,
            None,
            None,
            Some(review_snapshot),
        );
    }
    attachments::purge_sent_files(app, db, args.project_id);
    if is_all {
        orchestrator::forget_project(&app_state, args.project_id);
    }
    Ok(())
}

pub(crate) fn list_permission_rules_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<Vec<PermissionRule>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_permission_rules(args.project_id)
        .map_err(|error| error.to_string())
}

pub(crate) fn delete_permission_rule_exec(
    app: &AppHandle,
    args: DeletePermissionRuleArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.delete_permission_rule(args.project_id, &args.tool, &args.command)
        .map_err(|error| error.to_string())
}

pub(crate) fn load_history_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<Vec<VokiaEvent>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.load_history(args.project_id)
        .map_err(|error| error.to_string())
}

pub(super) async fn stop_project_work(state: &AppState, project_id: i64) {
    state.continuations.cancel_project(project_id);
    state.permissions.deny_project(project_id);
    state.sessions.close_project(project_id).await;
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
pub async fn set_permission_level(
    app: AppHandle,
    project_id: i64,
    level: String,
) -> Result<(), String> {
    set_permission_level_exec(&app, SetPermissionLevelArgs { project_id, level }).await
}

#[tauri::command]
pub async fn delete_project(app: AppHandle, id: i64) -> Result<(), ProjectError> {
    delete_project_exec(&app, DeleteProjectArgs { id }).await
}

#[tauri::command]
pub async fn clear_conversation(
    app: AppHandle,
    project_id: i64,
    scope: Option<crate::db::ClearConversationScope>,
) -> Result<(), String> {
    clear_conversation_exec(&app, ClearConversationArgs { project_id, scope }).await
}

#[tauri::command]
pub fn list_permission_rules(
    app: AppHandle,
    project_id: i64,
) -> Result<Vec<PermissionRule>, String> {
    list_permission_rules_exec(&app, ProjectIdArgs { project_id })
}

#[tauri::command]
pub fn delete_permission_rule(
    app: AppHandle,
    project_id: i64,
    tool: String,
    command: String,
) -> Result<(), String> {
    delete_permission_rule_exec(
        &app,
        DeletePermissionRuleArgs {
            project_id,
            tool,
            command,
        },
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LoadHistoryPageArgs {
    pub project_id: i64,
    #[serde(default)]
    pub scope_kind: Option<String>,
    #[serde(default)]
    pub channel_id: Option<i64>,
    #[serde(default)]
    pub item_id: Option<String>,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub before_id: Option<i64>,
    #[serde(default)]
    pub limit: Option<usize>,
}

pub(crate) fn load_history_page_exec(
    app: &AppHandle,
    args: LoadHistoryPageArgs,
) -> Result<HistoryPage, String> {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let scope = match args.scope_kind.as_deref() {
        Some("general") => HistoryScope::General,
        Some("channel") => {
            let cid = args
                .channel_id
                .ok_or_else(|| crate::i18n::text(locale, "commandsExt.projects.channelIdRequired").to_string())?;
            HistoryScope::Channel(cid)
        }
        Some("thread") => {
            let item = args
                .item_id
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| crate::i18n::text(locale, "commandsExt.projects.itemIdRequired").to_string())?;
            HistoryScope::Thread(item)
        }
        Some("agent") => {
            let agent = args
                .agent
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| crate::i18n::text(locale, "commandsExt.projects.agentRequired").to_string())?;
            HistoryScope::Agent(agent)
        }
        _ => HistoryScope::All,
    };
    db.load_history_page(args.project_id, &scope, args.before_id, args.limit.unwrap_or(80))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn load_history(app: AppHandle, project_id: i64) -> Result<Vec<VokiaEvent>, String> {
    let locale = crate::i18n::locale_from_app(&app);
    tauri::async_runtime::spawn_blocking(move || load_history_exec(&app, ProjectIdArgs { project_id }))
        .await
        .map_err(|error| {
            crate::i18n::format(
                locale,
                "commandsExt.projects.loadHistoryFailed",
                &[("error", &error.to_string())],
            )
        })?
}

pub(crate) fn load_thread_summaries_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<Vec<ThreadSummary>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.load_thread_summaries(args.project_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn load_thread_summaries(
    app: AppHandle,
    project_id: i64,
) -> Result<Vec<ThreadSummary>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        load_thread_summaries_exec(&app, ProjectIdArgs { project_id })
    })
    .await
    .map_err(|error| format!("Falha interna ao resumir threads: {error}"))?
}

#[allow(clippy::too_many_arguments)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListProjectFilesArgs {
    pub project_id: i64,
    pub query: Option<String>,
    pub limit: Option<usize>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFileEntry {
    pub path: String,
    pub name: String,
}

const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    ".nuxt",
    ".venv",
    "__pycache__",
    ".cache",
    ".idea",
    ".vscode",
];
const MAX_WALK_ENTRIES: usize = 5000;
const DEFAULT_FILE_LIMIT: usize = 30;
const MAX_FILE_LIMIT: usize = 200;

pub(crate) fn list_project_files_exec(
    app: &AppHandle,
    args: ListProjectFilesArgs,
) -> Result<Vec<ProjectFileEntry>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let project = db.project(args.project_id).map_err(|error| error.to_string())?;
    let root = std::path::Path::new(project.path.trim());
    if project.path.trim().is_empty() || !root.is_dir() {
        return Ok(Vec::new());
    }
    let query = args
        .query
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_lowercase();
    let limit = args
        .limit
        .unwrap_or(DEFAULT_FILE_LIMIT)
        .clamp(1, MAX_FILE_LIMIT);

    let mut queue = std::collections::VecDeque::new();
    queue.push_back(root.to_path_buf());
    let mut visited = 0usize;
    let mut scored: Vec<(u8, usize, ProjectFileEntry)> = Vec::new();

    while let Some(dir) = queue.pop_front() {
        if visited >= MAX_WALK_ENTRIES {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited >= MAX_WALK_ENTRIES {
                break;
            }
            let file_name = entry.file_name();
            let name_str = file_name.to_string_lossy();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_dir() {
                if !SKIP_DIRS.contains(&name_str.as_ref()) {
                    queue.push_back(entry.path());
                }
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            let entry_path = entry.path();
            let Ok(rel) = entry_path.strip_prefix(root) else {
                continue;
            };
            let rel_path = rel.to_string_lossy().replace('\\', "/");
            let name = name_str.into_owned();
            if query.is_empty() {
                let depth = rel_path.matches('/').count();
                scored.push((0, depth, ProjectFileEntry { path: rel_path, name }));
                if scored.len() >= limit * 4 {
                    break;
                }
            } else {
                let name_lower = name.to_lowercase();
                let path_lower = rel_path.to_lowercase();
                let rank = if name_lower.starts_with(&query) {
                    0
                } else if name_lower.contains(&query) {
                    1
                } else if path_lower.contains(&query) {
                    2
                } else {
                    continue;
                };
                let depth = rel_path.matches('/').count();
                scored.push((rank, depth, ProjectFileEntry { path: rel_path, name }));
            }
        }
    }

    scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.path.cmp(&b.2.path)));
    Ok(scored.into_iter().take(limit).map(|(_, _, entry)| entry).collect())
}

#[tauri::command]
pub fn list_project_files(
    app: AppHandle,
    project_id: i64,
    query: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<ProjectFileEntry>, String> {
    list_project_files_exec(
        &app,
        ListProjectFilesArgs {
            project_id,
            query,
            limit,
        },
    )
}

#[tauri::command]
pub async fn load_history_page(
    app: AppHandle,
    project_id: i64,
    scope_kind: Option<String>,
    channel_id: Option<i64>,
    item_id: Option<String>,
    agent: Option<String>,
    before_id: Option<i64>,
    limit: Option<usize>,
) -> Result<HistoryPage, String> {
    tauri::async_runtime::spawn_blocking(move || {
        load_history_page_exec(
            &app,
            LoadHistoryPageArgs {
                project_id,
                scope_kind,
                channel_id,
                item_id,
                agent,
                before_id,
                limit,
            },
        )
    })
    .await
    .map_err(|error| format!("Falha interna ao paginar histórico: {error}"))?
}
