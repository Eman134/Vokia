use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{BacklogItem, DbState, Project, ProjectCardSettings};
use crate::i18n::{self, locale_from_app, Locale};
use crate::orchestration::worktree_policy::{WORKSPACE_LOCAL, WORKSPACE_WORKTREE};
use crate::projects::github_items::{self, GithubItem, GithubItemKind};
use crate::projects::worktree::{self, BranchOption, CopySource, WorktreeEntry, WorktreeRequest};
use crate::projects::inspect_folder;

use super::backlog::{notify_backlog_changed, ProjectIdArgs};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum WorkspaceMode {
    #[default]
    Auto,
    Worktree,
    Local,
}

impl WorkspaceMode {
    fn stored(self) -> Option<&'static str> {
        match self {
            WorkspaceMode::Auto => None,
            WorkspaceMode::Worktree => Some(WORKSPACE_WORKTREE),
            WorkspaceMode::Local => Some(WORKSPACE_LOCAL),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CardWorkspaceInput {
    #[serde(default)]
    pub mode: WorkspaceMode,
    pub base_ref: Option<String>,
    pub branch: Option<String>,
    #[serde(default)]
    pub use_existing_branch: bool,
    pub pull_request: Option<u64>,
    pub copy_from: Option<CopyFromInput>,
}

impl CardWorkspaceInput {
    fn has_worktree_options(&self) -> bool {
        let filled = |value: &Option<String>| value.as_deref().is_some_and(|text| !text.trim().is_empty());
        filled(&self.base_ref)
            || filled(&self.branch)
            || self.use_existing_branch
            || self.pull_request.is_some()
            || self.copy_from.is_some()
    }
}

// itemId ausente copia do checkout principal do projeto; presente, do worktree daquele card.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CopyFromInput {
    pub item_id: Option<String>,
    #[serde(default)]
    pub include_changes: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetItemWorkspaceModeArgs {
    pub project_id: i64,
    pub item_id: String,
    pub mode: WorkspaceMode,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListGithubItemsArgs {
    pub project_id: i64,
    pub kind: GithubItemKind,
    pub search: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FetchGithubItemArgs {
    pub project_id: i64,
    pub reference: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CardWorkspaceOptions {
    is_git_repo: bool,
    can_branch: bool,
    current_branch: Option<String>,
    github_repo: Option<String>,
    gh_installed: bool,
    branches: Vec<BranchOption>,
    worktrees: Vec<WorktreeEntry>,
    worktree_include: Vec<String>,
}

fn error_text(locale: Locale, key: &str) -> String {
    i18n::text(locale, &format!("cardWorkspace.errors.{key}")).to_string()
}

fn load_project(app: &AppHandle, project_id: i64) -> Result<Project, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.project(project_id).map_err(|error| error.to_string())
}

fn worktrees_root(app: &AppHandle, project_id: i64) -> Result<PathBuf, String> {
    let data_dir = app.path().app_data_dir().map_err(|error| error.to_string())?;
    Ok(worktree::project_worktrees_dir(&data_dir, project_id))
}

// Recusa a combinação inválida antes de criar o card, para não sobrar card nem branch pela metade.
pub(crate) fn validate(input: &CardWorkspaceInput, locale: Locale) -> Result<(), String> {
    if input.mode != WorkspaceMode::Worktree && input.has_worktree_options() {
        return Err(error_text(locale, "optionsNeedWorktreeMode"));
    }
    let branch_missing = input.branch.as_deref().is_none_or(|branch| branch.trim().is_empty());
    if input.use_existing_branch && branch_missing {
        return Err(error_text(locale, "existingBranchNeedsName"));
    }
    if input.use_existing_branch && (input.pull_request.is_some() || input.copy_from.is_some()) {
        return Err(error_text(locale, "existingBranchExclusive"));
    }
    Ok(())
}

fn copy_source(
    app: &AppHandle,
    project: &Project,
    copy_from: &CopyFromInput,
    locale: Locale,
) -> Result<CopySource, String> {
    let path = match copy_from.item_id.as_deref().map(str::trim).filter(|id| !id.is_empty()) {
        None => PathBuf::from(&project.path),
        Some(item_id) => {
            let state = app.state::<DbState>();
            let db = state.require().map_err(|error| error.to_string())?;
            let card = db.read_card(project.id, item_id).map_err(|error| error.to_string())?;
            card.worktree_path
                .map(PathBuf::from)
                .filter(|path| path.is_dir())
                .ok_or_else(|| {
                    i18n::format(
                        locale,
                        "cardWorkspace.errors.sourceWithoutWorktree",
                        &[("item", item_id)],
                    )
                })?
        }
    };
    Ok(CopySource {
        path,
        include_changes: copy_from.include_changes,
    })
}

// A base padrão do projeto só entra quando o pedido não escolheu de onde partir.
fn starts_from_project_default(input: &CardWorkspaceInput) -> bool {
    let base_missing = input.base_ref.as_deref().is_none_or(|base| base.trim().is_empty());
    base_missing && !input.use_existing_branch && input.pull_request.is_none() && input.copy_from.is_none()
}

fn card_settings(app: &AppHandle, project_id: i64) -> Result<ProjectCardSettings, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.card_settings(project_id).map_err(|error| error.to_string())
}

// Chamado logo depois de criar o card: grava a escolha e, no modo worktree, já prepara a pasta e a branch.
pub(crate) async fn apply(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    input: CardWorkspaceInput,
) -> Result<(), String> {
    let locale = locale_from_app(app);
    if input.mode == WorkspaceMode::Worktree {
        let project = load_project(app, project_id)?;
        let project_dir = Path::new(&project.path);
        if !worktree::can_branch(project_dir).await {
            return Err(error_text(locale, "notGitRepo"));
        }
        let copy_from = input
            .copy_from
            .as_ref()
            .map(|copy_from| copy_source(app, &project, copy_from, locale))
            .transpose()?;
        let base_ref = if starts_from_project_default(&input) {
            card_settings(app, project_id)?.default_base_ref
        } else {
            input.base_ref
        };
        let request = WorktreeRequest {
            branch: input.branch,
            base_ref,
            pull_request: input.pull_request,
            existing_branch: input.use_existing_branch,
            copy_from,
        };
        let accelerate = worktree::WorktreeAccelerate {
            copy_paths: project.worktree_copy_paths.clone(),
            cache_node: project.worktree_cache_node,
            cache_rust: project.worktree_cache_rust,
        };
        let created = worktree::create_with_options(
            project_dir,
            &worktrees_root(app, project_id)?,
            item_id,
            &request,
            project.setup_command.as_deref(),
            &accelerate,
        )
        .await
        .map_err(|error| error.localized(locale))?;
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        let path = created.path.to_string_lossy();
        db.set_item_worktree(project_id, item_id, Some(&path), Some(&created.branch))
            .map_err(|error| error.to_string())?;
        let activity = i18n::format(
            locale,
            "cardWorkspace.activity.worktreeCreated",
            &[("branch", &created.branch), ("path", &path)],
        );
        db.add_card_activity(project_id, item_id, &activity)
            .map_err(|error| error.to_string())?;
    }
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.set_item_workspace_mode(project_id, item_id, input.mode.stored())
        .map_err(|error| error.to_string())
}

pub(crate) fn set_item_workspace_mode_exec(
    app: &AppHandle,
    args: SetItemWorkspaceModeArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.set_item_workspace_mode(args.project_id, &args.item_id, args.mode.stored())
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) async fn card_workspace_options_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<CardWorkspaceOptions, String> {
    let project = load_project(app, args.project_id)?;
    let project_dir = Path::new(&project.path);
    let gh_installed = github_items::gh_installed();
    if !worktree::is_git_repo(project_dir).await {
        return Ok(CardWorkspaceOptions {
            is_git_repo: false,
            can_branch: false,
            current_branch: None,
            github_repo: None,
            gh_installed,
            branches: Vec::new(),
            worktrees: Vec::new(),
            worktree_include: Vec::new(),
        });
    }
    let locale = locale_from_app(app);
    let (branches_res, worktrees_res, inspect_res, can_branch) = tokio::join!(
        worktree::list_branches(project_dir),
        worktree::list_worktrees(project_dir),
        inspect_folder(&project.path),
        worktree::can_branch(project_dir),
    );
    let branches = branches_res.map_err(|error| error.localized(locale))?;
    let mut worktrees = worktrees_res.map_err(|error| error.localized(locale))?;
    let cards = {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        db.list_backlog(args.project_id)
            .map_err(|error| error.to_string())?
            .items
    };
    let root = worktrees_root(app, args.project_id)?;
    for entry in worktrees.iter_mut().filter(|entry| !entry.is_main) {
        entry.item_id = card_of_worktree(&cards, &root, Path::new(&entry.path));
    }
    let github_repo = inspect_res
        .ok()
        .and_then(|info| info.github_repo().map(str::to_string));
    // Vem do worktree, não de `branches`: a lista tem teto e não traz repositório sem commit.
    let current_branch = worktrees
        .iter()
        .find(|entry| entry.current)
        .and_then(|entry| entry.branch.clone());
    Ok(CardWorkspaceOptions {
        is_git_repo: true,
        can_branch,
        current_branch,
        github_repo,
        gh_installed,
        branches,
        worktrees,
        worktree_include: worktree::worktree_include_entries(project_dir)
            .iter()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect(),
    })
}

// O git devolve barras normais e o banco guarda as do Windows: a comparação é pelo caminho canônico.
fn card_of_worktree(cards: &[BacklogItem], root: &Path, path: &Path) -> Option<String> {
    let target = worktree::canonical(path);
    cards
        .iter()
        .find(|card| {
            card.worktree_path
                .as_deref()
                .is_some_and(|stored| worktree::canonical(Path::new(stored)) == target)
                || worktree::canonical(&worktree::worktree_path_for(root, &card.id)) == target
        })
        .map(|card| card.id.clone())
}

pub(crate) async fn list_github_items_exec(
    app: &AppHandle,
    args: ListGithubItemsArgs,
) -> Result<Vec<GithubItem>, String> {
    let project = load_project(app, args.project_id)?;
    github_items::list_github_items(
        Path::new(&project.path),
        args.kind,
        args.search.as_deref(),
        args.limit,
    )
    .await
    .map_err(|error| error.localized(locale_from_app(app)))
}

pub(crate) async fn fetch_github_item_exec(
    app: &AppHandle,
    args: FetchGithubItemArgs,
) -> Result<GithubItem, String> {
    let project = load_project(app, args.project_id)?;
    github_items::fetch_github_item(Path::new(&project.path), &args.reference)
        .await
        .map_err(|error| error.localized(locale_from_app(app)))
}

#[tauri::command]
pub async fn card_workspace_options(
    app: AppHandle,
    project_id: i64,
) -> Result<CardWorkspaceOptions, String> {
    card_workspace_options_exec(&app, ProjectIdArgs { project_id }).await
}

#[tauri::command]
pub async fn list_github_items(
    app: AppHandle,
    project_id: i64,
    kind: GithubItemKind,
    search: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<GithubItem>, String> {
    list_github_items_exec(
        &app,
        ListGithubItemsArgs {
            project_id,
            kind,
            search,
            limit,
        },
    )
    .await
}

#[tauri::command]
pub async fn fetch_github_item(
    app: AppHandle,
    project_id: i64,
    reference: String,
) -> Result<GithubItem, String> {
    fetch_github_item_exec(&app, FetchGithubItemArgs { project_id, reference }).await
}

#[tauri::command]
pub fn set_item_workspace_mode(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    mode: WorkspaceMode,
) -> Result<(), String> {
    set_item_workspace_mode_exec(
        &app,
        SetItemWorkspaceModeArgs {
            project_id,
            item_id,
            mode,
        },
    )
}
