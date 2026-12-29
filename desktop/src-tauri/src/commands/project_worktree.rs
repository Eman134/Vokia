use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{DbState, Project};
use crate::i18n::{self, locale_from_app};
use crate::projects::worktree::{self, WorktreeAccelerate, WorktreeRequest};

static WORKTREE_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateProjectWorktreeArgs {
    pub project_id: i64,
    #[serde(default)]
    pub base_ref: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub use_existing_branch: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedProjectWorktree {
    pub path: String,
    pub branch: String,
    pub base_ref: Option<String>,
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

fn next_worktree_slug(name: Option<&str>, branch: Option<&str>) -> String {
    let preferred = name
        .or(branch)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(raw) = preferred {
        let slug: String = raw
            .chars()
            .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '-' })
            .collect();
        let trimmed = slug.trim_matches('-');
        if !trimmed.is_empty() {
            return trimmed.chars().take(48).collect();
        }
    }
    let now = chrono::Utc::now().timestamp_millis();
    let seq = WORKTREE_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("wt-{:x}-{seq}", now & 0xffff_ffff)
}

fn free_slug(root: &Path, slug: String) -> String {
    if !root.join(&slug).exists() {
        return slug;
    }
    (2..)
        .map(|number| format!("{slug}-{number}"))
        .find(|candidate| !root.join(candidate).exists())
        .unwrap_or(slug)
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

pub(crate) async fn create_project_worktree_exec(
    app: &AppHandle,
    args: CreateProjectWorktreeArgs,
) -> Result<CreatedProjectWorktree, String> {
    let locale = locale_from_app(app);
    let project = load_project(app, args.project_id)?;
    let project_dir = Path::new(&project.path);
    if !worktree::is_git_repo(project_dir).await || !worktree::can_branch(project_dir).await {
        return Err(i18n::text(locale, "cardWorkspace.notGitRepo").to_string());
    }
    let base_ref = clean_opt(args.base_ref);
    let branch = clean_opt(args.branch);
    let name = clean_opt(args.name);
    let root = worktrees_root(app, args.project_id)?;
    let mut slug = next_worktree_slug(name.as_deref(), branch.as_deref());
    // Quem abre uma branch pronta não escolheu a pasta: uma homônima que sobrou não impede.
    if args.use_existing_branch && name.is_none() {
        slug = free_slug(&root, slug);
    }
    let request = WorktreeRequest {
        branch,
        base_ref: base_ref.clone(),
        existing_branch: args.use_existing_branch,
        ..WorktreeRequest::default()
    };
    let accelerate = WorktreeAccelerate {
        copy_paths: project.worktree_copy_paths.clone(),
        // Em worktrees avulsos, sempre tenta reaproveitar node_modules quando o lockfile é idêntico.
        cache_node: true,
        cache_rust: project.worktree_cache_rust,
    };
    let created = worktree::create_with_options(
        project_dir,
        &root,
        &slug,
        &request,
        project.setup_command.as_deref(),
        &accelerate,
    )
    .await
    .map_err(|error| error.localized(locale))?;
    worktree::mark_manual(&created.path)
        .await
        .map_err(|error| error.localized(locale))?;
    Ok(CreatedProjectWorktree {
        path: created.path.to_string_lossy().into_owned(),
        branch: created.branch,
        base_ref,
    })
}

#[tauri::command]
pub async fn create_project_worktree(
    app: AppHandle,
    project_id: i64,
    base_ref: Option<String>,
    branch: Option<String>,
    name: Option<String>,
    use_existing_branch: Option<bool>,
) -> Result<CreatedProjectWorktree, String> {
    create_project_worktree_exec(
        &app,
        CreateProjectWorktreeArgs {
            project_id,
            base_ref,
            branch,
            name,
            use_existing_branch: use_existing_branch.unwrap_or(false),
        },
    )
    .await
}
