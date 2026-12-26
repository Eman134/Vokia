use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::access::WorkspaceRoot;
use super::git_parse::{
    clean_git_ref, diff_range, parse_name_status_z, parse_porcelain_z, WorkspaceGitEntry, UNTRACKED,
};
use super::git_repo::{trimmed_text, GitRepo};
use super::git_totals::{diff_totals, WorkspaceDiffTotals};

const PORCELAIN_ALL: [&str; 4] = ["status", "--porcelain=v1", "-z", "-uall"];


#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceGitStatusArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    #[serde(default)]
    pub base_ref: Option<String>,
    #[serde(default)]
    pub target_ref: Option<String>,
    #[serde(default)]
    pub include_totals: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceGitStatus {
    pub is_git_repo: bool,
    pub branch: Option<String>,
    pub entries: Vec<WorkspaceGitEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub totals: Option<WorkspaceDiffTotals>,
}

impl WorkspaceGitStatus {
    fn not_a_repo(branch: Option<String>) -> Self {
        Self { is_git_repo: false, branch, entries: Vec::new(), totals: None }
    }

    fn repo(branch: Option<String>, entries: Vec<WorkspaceGitEntry>) -> Self {
        Self { is_git_repo: true, branch, entries, totals: None }
    }
}

pub(crate) async fn workspace_git_status_exec(
    app: &AppHandle,
    args: WorkspaceGitStatusArgs,
) -> Result<WorkspaceGitStatus, String> {
    let root = WorkspaceRoot::authorize(app, args.project_id, args.root_path.as_deref())?;
    let base_ref = clean_git_ref(root.locale, args.base_ref.as_deref())?;
    let target_ref = clean_git_ref(root.locale, args.target_ref.as_deref())?;
    let Some(git) = root.git() else {
        return Ok(WorkspaceGitStatus::not_a_repo(None));
    };
    let branch_out = git.output(&["rev-parse", "--abbrev-ref", "HEAD"]).await?;
    if !branch_out.status.success() {
        return Ok(WorkspaceGitStatus::not_a_repo(None));
    }
    let branch = Some(trimmed_text(&branch_out.stdout)).filter(|value| !value.is_empty());
    let range = diff_range(base_ref, target_ref);
    let mut status = match &range {
        Some(range) => ref_status(&git, branch, range, target_ref.is_none()).await?,
        None => worktree_status(&git, branch).await?,
    };
    if args.include_totals && status.is_git_repo {
        status.totals = Some(diff_totals(&root, &git, range.as_deref(), &status.entries).await);
    }
    Ok(status)
}

// Comparando com a árvore de trabalho, arquivos novos não aparecem no diff e entram pelo status.
async fn ref_status(
    git: &GitRepo,
    branch: Option<String>,
    range: &str,
    include_untracked: bool,
) -> Result<WorkspaceGitStatus, String> {
    let diff_out = git.run_checked(&["diff", "--name-status", "-z", range]).await?;
    let mut by_path: HashMap<String, String> = parse_name_status_z(&diff_out.stdout)
        .into_iter()
        .map(|entry| (entry.path, entry.status))
        .collect();
    if include_untracked {
        let status = git.stdout(&PORCELAIN_ALL).await.unwrap_or_default();
        for entry in parse_porcelain_z(status.as_bytes()) {
            if entry.status == UNTRACKED {
                by_path.entry(entry.path).or_insert(entry.status);
            }
        }
    }
    let mut entries: Vec<WorkspaceGitEntry> =
        by_path.into_iter().map(|(path, status)| WorkspaceGitEntry { path, status }).collect();
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(WorkspaceGitStatus::repo(branch, entries))
}

async fn worktree_status(git: &GitRepo, branch: Option<String>) -> Result<WorkspaceGitStatus, String> {
    let status_out = git.output(&PORCELAIN_ALL).await?;
    if !status_out.status.success() {
        return Ok(WorkspaceGitStatus::not_a_repo(branch));
    }
    Ok(WorkspaceGitStatus::repo(branch, parse_porcelain_z(&status_out.stdout)))
}
