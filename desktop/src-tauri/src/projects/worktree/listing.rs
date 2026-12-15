use std::path::Path;

use serde::Serialize;

use super::error::WorktreeError;
use super::git::{REMOTES_REF_PREFIX, find_git, git};

pub(super) const MAX_BRANCH_OPTIONS: usize = 200;
pub(super) const REMOTE_HEAD_SUFFIX: &str = "/HEAD";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchOption {
    pub name: String,
    pub remote: bool,
    pub current: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeEntry {
    pub path: String,
    pub branch: Option<String>,
    pub head: String,
    pub is_main: bool,
    pub dirty: bool,
    pub item_id: Option<String>,
}

pub async fn list_branches(project_dir: &Path) -> Result<Vec<BranchOption>, WorktreeError> {
    let git_path = find_git()?;
    let raw = git(
        &git_path,
        project_dir,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname)\t%(refname:short)\t%(HEAD)",
            "refs/heads",
            "refs/remotes",
        ],
    )
    .await?;
    Ok(raw
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let full = parts.next()?;
            let name = parts.next()?.trim();
            let head = parts.next().unwrap_or_default().trim();
            let remote = full.starts_with(REMOTES_REF_PREFIX);
            if name.is_empty() || (remote && full.ends_with(REMOTE_HEAD_SUFFIX)) {
                return None;
            }
            Some(BranchOption {
                name: name.to_string(),
                remote,
                current: head == "*",
            })
        })
        .take(MAX_BRANCH_OPTIONS)
        .collect())
}

// Lê `git worktree list --porcelain`: o primeiro bloco é o checkout principal; bare e prunable ficam de fora.
pub async fn list_worktrees(project_dir: &Path) -> Result<Vec<WorktreeEntry>, WorktreeError> {
    let git_path = find_git()?;
    let raw = git(&git_path, project_dir, &["worktree", "list", "--porcelain"]).await?;
    let mut entries = Vec::new();
    for block in raw.split("\n\n") {
        let mut path = None;
        let mut head = String::new();
        let mut branch = None;
        let mut skip = false;
        for line in block.lines() {
            if let Some(value) = line.strip_prefix("worktree ") {
                path = Some(value.to_string());
            } else if let Some(value) = line.strip_prefix("HEAD ") {
                head = value.to_string();
            } else if let Some(value) = line.strip_prefix("branch ") {
                branch = Some(value.strip_prefix("refs/heads/").unwrap_or(value).to_string());
            } else if line == "bare" || line.starts_with("prunable") {
                skip = true;
            }
        }
        let Some(path) = path.filter(|_| !skip) else {
            continue;
        };
        let dirty = !git(&git_path, Path::new(&path), &["status", "--porcelain"])
            .await
            .unwrap_or_default()
            .is_empty();
        entries.push(WorktreeEntry {
            is_main: entries.is_empty(),
            path,
            branch,
            head,
            dirty,
            item_id: None,
        });
    }
    Ok(entries)
}
