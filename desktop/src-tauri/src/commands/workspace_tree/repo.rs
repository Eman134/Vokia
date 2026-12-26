use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::i18n::{self, locale_from_app};
use crate::state::AppState;

use super::access::WorkspaceRoot;
use super::git_parse::clean_git_ref;
use super::git_sync::run_sync_action;

const LAST_COMMIT_FORMAT: &str = "--format=%H%x1f%h%x1f%at%x1f%s";
pub(super) const FIELD_SEPARATOR: char = '\x1f';


#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitRootArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitLastCommit {
    pub sha: String,
    pub short_sha: String,
    pub summary: String,
    pub timestamp: i64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitRepoSummary {
    pub branch: Option<String>,
    pub remote: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub last_commit: Option<GitLastCommit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitCommitFilesArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    pub paths: Vec<String>,
    pub summary: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitSyncActionArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    pub action: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitCheckoutBranchArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    pub branch: String,
}

impl GitLastCommit {
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim().split(FIELD_SEPARATOR);
        let sha = parts.next()?.to_string();
        let short_sha = parts.next()?.to_string();
        let timestamp = parts.next()?.parse::<i64>().ok()?;
        let summary = parts.next()?.to_string();
        Some(Self { sha, short_sha, summary, timestamp })
    }
}

#[tauri::command]
pub async fn git_repo_summary(app: AppHandle, args: GitRootArgs) -> Result<GitRepoSummary, String> {
    let root = WorkspaceRoot::authorize(&app, args.project_id, args.root_path.as_deref())?;
    let Some(git) = root.git() else {
        return Ok(GitRepoSummary::default());
    };
    let branch = git.trimmed(&["rev-parse", "--abbrev-ref", "HEAD"]).await;
    let remote = git.primary_remote().await;
    let (behind, ahead) = git
        .stdout(&["rev-list", "--left-right", "--count", "@{upstream}...HEAD"])
        .await
        .map(|text| parse_behind_ahead(&text))
        .unwrap_or_default();
    let last_commit = git
        .stdout(&["log", "-1", LAST_COMMIT_FORMAT])
        .await
        .and_then(|text| GitLastCommit::parse(&text));
    Ok(GitRepoSummary { branch, remote, ahead, behind, last_commit })
}

fn parse_behind_ahead(text: &str) -> (u32, u32) {
    let mut parts = text.split_whitespace();
    let behind = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let ahead = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    (behind, ahead)
}

#[tauri::command]
pub async fn git_commit_files(app: AppHandle, args: GitCommitFilesArgs) -> Result<GitLastCommit, String> {
    let locale = locale_from_app(&app);
    let summary = args.summary.trim().to_string();
    if summary.is_empty() {
        return Err(i18n::text(locale, "commands.workspaceTree.commitSummaryRequired").to_string());
    }
    if args.paths.is_empty() {
        return Err(i18n::text(locale, "commands.workspaceTree.commitPathsRequired").to_string());
    }
    let root = WorkspaceRoot::authorize(&app, args.project_id, args.root_path.as_deref())?;
    for rel in &args.paths {
        root.join(Some(rel))?;
    }
    let git = root.require_git()?;
    let mut add_args = vec!["add", "--"];
    add_args.extend(args.paths.iter().map(String::as_str));
    git.run_checked(&add_args).await?;

    let mut commit_args = vec!["commit", "-m", summary.as_str()];
    if let Some(desc) = args.description.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        commit_args.extend(["-m", desc]);
    }
    git.run_checked(&commit_args).await?;

    let log_out = git.run_checked(&["log", "-1", LAST_COMMIT_FORMAT]).await?;
    Ok(GitLastCommit::parse(&String::from_utf8_lossy(&log_out.stdout))
        .unwrap_or(GitLastCommit { summary, ..GitLastCommit::default() }))
}

#[tauri::command]
pub async fn git_undo_last_commit(app: AppHandle, args: GitRootArgs) -> Result<(), String> {
    let root = WorkspaceRoot::authorize(&app, args.project_id, args.root_path.as_deref())?;
    root.require_git()?.run_checked(&["reset", "--soft", "HEAD~1"]).await?;
    Ok(())
}

#[tauri::command]
pub async fn git_sync_action(app: AppHandle, args: GitSyncActionArgs) -> Result<String, String> {
    run_sync_action(&app, args).await
}

#[tauri::command]
pub async fn git_checkout_branch(app: AppHandle, args: GitCheckoutBranchArgs) -> Result<(), String> {
    git_checkout_branch_exec(&app, args).await
}

pub(crate) async fn git_checkout_branch_exec(app: &AppHandle, args: GitCheckoutBranchArgs) -> Result<(), String> {
    let root = WorkspaceRoot::authorize(app, args.project_id, args.root_path.as_deref())?;
    // Trocar os arquivos embaixo de um agente em execução corromperia o trabalho dele.
    if has_running_agent(app, args.project_id)? {
        return Err(i18n::text(root.locale, "commands.workspaceTree.checkoutAgentRunning").to_string());
    }
    let branch = clean_git_ref(root.locale, Some(&args.branch))?
        .ok_or_else(|| i18n::text(root.locale, "commands.workspaceTree.branchRequired").to_string())?;
    // O separador obriga o git a ler o nome como revisão: sem ele, um nome de arquivo descartaria as alterações.
    root.require_git()?.run_checked(&["checkout", branch, "--"]).await?;
    Ok(())
}

fn has_running_agent(app: &AppHandle, project_id: i64) -> Result<bool, String> {
    let state = app.state::<AppState>();
    let flow = state.flow.lock().map_err(|error| error.to_string())?;
    Ok(flow.active_running_count(project_id) > 0)
}
