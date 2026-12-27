use std::path::{Path, PathBuf};
use std::time::Duration;

use super::error::WorktreeError;
use super::super::process::{run, tail, RunError, GIT_PROGRAM};

pub(super) const FETCH_TIMEOUT: Duration = Duration::from_secs(120);
pub(super) const DEFAULT_REMOTE: &str = "origin";
pub(super) const REMOTES_REF_PREFIX: &str = "refs/remotes/";

// Id com caractere fora de [A-Za-z0-9._-] vira "-" para caber em nome de branch e de pasta.
pub(super) fn safe_name(item_id: &str) -> String {
    item_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect()
}

pub(super) fn find_git() -> Result<PathBuf, WorktreeError> {
    which::which(GIT_PROGRAM)
        .map_err(|_| WorktreeError::GitNotInstalled)
}

pub async fn is_git_repo(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let Ok(git_path) = find_git() else {
        return false;
    };
    matches!(
        git(&git_path, dir, &["rev-parse", "--is-inside-work-tree"]).await,
        Ok(output) if output == "true"
    )
}

// Repositório recém-criado tem branch atual mas nenhum commit: `worktree add` recusa com "invalid reference".
pub async fn can_branch(dir: &Path) -> bool {
    if !is_git_repo(dir).await {
        return false;
    }
    let Ok(git_path) = find_git() else {
        return false;
    };
    git(&git_path, dir, &["rev-parse", "--verify", "--quiet", "HEAD"])
        .await
        .is_ok()
}

pub(super) fn spawn_error(error: RunError) -> WorktreeError {
    match error {
        RunError::Spawn(error) => {
            WorktreeError::GitExecFailed(error.to_string())
        }
        RunError::TimedOut => WorktreeError::GitNoResponse,
    }
}

pub(super) async fn git(git: &Path, dir: &Path, args: &[&str]) -> Result<String, WorktreeError> {
    let output = run(git, args, Some(dir), None).await.map_err(spawn_error)?;
    if !output.status.success() {
        return Err(WorktreeError::Git(tail(&output)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub(super) async fn branch_exists(git_path: &Path, dir: &Path, branch: &str) -> Result<bool, WorktreeError> {
    let reference = format!("refs/heads/{branch}");
    let output = run(
        git_path,
        &["rev-parse", "--verify", "--quiet", &reference],
        Some(dir),
        None,
    )
    .await
    .map_err(spawn_error)?;
    Ok(output.status.success())
}

pub(super) async fn validate_branch_name(
    git_path: &Path,
    project_dir: &Path,
    branch: &str,
) -> Result<(), WorktreeError> {
    let output = run(
        git_path,
        &["check-ref-format", "--branch", branch],
        Some(project_dir),
        None,
    )
    .await
    .map_err(spawn_error)?;
    if output.status.success() && !branch.starts_with('-') {
        Ok(())
    } else {
        Err(WorktreeError::InvalidBranch(branch.to_string()))
    }
}

pub(super) async fn fetch(git_path: &Path, project_dir: &Path, args: &[&str]) -> Result<(), WorktreeError> {
    let mut full = vec!["fetch", "--quiet"];
    full.extend_from_slice(args);
    let output = run(git_path, &full, Some(project_dir), Some(FETCH_TIMEOUT))
        .await
        .map_err(spawn_error)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(WorktreeError::Git(tail(&output)))
    }
}

// Ref remota (origin/x) é atualizada antes de virar base; sem rede, segue com a cópia local que já existe.
pub(super) async fn refresh_remote_ref(git_path: &Path, project_dir: &Path, reference: &str) {
    let Ok(full) = git(
        git_path,
        project_dir,
        &["rev-parse", "--symbolic-full-name", reference],
    )
    .await
    else {
        return;
    };
    let Some((remote, branch)) = full
        .strip_prefix(REMOTES_REF_PREFIX)
        .and_then(|rest| rest.split_once('/'))
    else {
        return;
    };
    if let Err(error) = fetch(git_path, project_dir, &[remote, branch]).await {
        crate::diagnostics::log_warn!("Não foi possível atualizar {reference}; usando a cópia local: {error}");
    }
}

pub(crate) async fn current_branch_of(worktree_path: &Path) -> Option<String> {
    let git_path = find_git().ok()?;
    git(&git_path, worktree_path, &["branch", "--show-current"])
        .await
        .ok()
        .filter(|branch| !branch.is_empty())
}
