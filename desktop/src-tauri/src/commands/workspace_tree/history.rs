use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::i18n;

use super::access::WorkspaceRoot;
use super::file_content::MAX_DIFF_LINES;
use super::git_parse::{clean_git_ref, parse_name_status_z, parse_unified_diff, WorkspaceDiffLine, WorkspaceGitEntry};
use super::repo::FIELD_SEPARATOR;

const DEFAULT_HISTORY_LIMIT: u32 = 60;
const MAX_HISTORY_LIMIT: u32 = 200;
const HISTORY_FORMAT: &str = "--format=%H%x1f%h%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s";
const HEAD_REF_PREFIX: &str = "HEAD -> ";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitCommitHistoryArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitCommitNode {
    pub sha: String,
    pub short_sha: String,
    pub parents: Vec<String>,
    pub author: String,
    pub timestamp: i64,
    pub refs: Vec<String>,
    pub summary: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitCommitFilesDiffArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    pub sha: String,
    #[serde(default)]
    pub relative_path: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitCommitDiffResult {
    pub files: Vec<WorkspaceGitEntry>,
    pub diff_lines: Vec<WorkspaceDiffLine>,
}

impl GitCommitNode {
    fn parse(line: &str) -> Option<Self> {
        let mut parts = line.split(FIELD_SEPARATOR);
        let sha = parts.next().filter(|s| !s.is_empty())?.to_string();
        let short_sha = parts.next().unwrap_or_default().to_string();
        let parents = parts.next().unwrap_or_default().split_whitespace().map(str::to_string).collect();
        let author = parts.next().unwrap_or_default().to_string();
        let timestamp = parts.next().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        let refs = parts
            .next()
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|r| !r.is_empty())
            .map(|r| r.strip_prefix(HEAD_REF_PREFIX).unwrap_or(r).to_string())
            .collect();
        let summary = parts.next().unwrap_or_default().to_string();
        Some(Self { sha, short_sha, parents, author, timestamp, refs, summary })
    }
}

#[tauri::command]
pub async fn git_commit_history(app: AppHandle, args: GitCommitHistoryArgs) -> Result<Vec<GitCommitNode>, String> {
    let root = WorkspaceRoot::authorize(&app, args.project_id, args.root_path.as_deref())?;
    let Some(git) = root.git() else {
        return Ok(Vec::new());
    };
    let limit = args.limit.unwrap_or(DEFAULT_HISTORY_LIMIT).clamp(1, MAX_HISTORY_LIMIT).to_string();
    let log = git
        .stdout(&["log", "--all", "--topo-order", "--decorate=short", HISTORY_FORMAT, "-n", &limit])
        .await
        .unwrap_or_default();
    Ok(log.lines().filter_map(GitCommitNode::parse).collect())
}

#[tauri::command]
pub async fn git_commit_files_diff(
    app: AppHandle,
    args: GitCommitFilesDiffArgs,
) -> Result<GitCommitDiffResult, String> {
    let root = WorkspaceRoot::authorize(&app, args.project_id, args.root_path.as_deref())?;
    let sha = clean_git_ref(root.locale, Some(&args.sha))?
        .ok_or_else(|| i18n::text(root.locale, "commands.workspaceTree.commitShaRequired").to_string())?;
    let git = root.require_git()?;
    let files = git
        .stdout(&["diff-tree", "--no-commit-id", "--name-status", "-r", "-z", "--root", sha])
        .await
        .map(|out| parse_name_status_z(out.as_bytes()))
        .unwrap_or_default();
    let Some(rel) = args.relative_path.as_deref().or_else(|| files.first().map(|f| f.path.as_str())) else {
        return Ok(GitCommitDiffResult { files, diff_lines: Vec::new() });
    };
    root.join(Some(rel))?;
    let mut diff_lines = git
        .stdout(&["show", "--no-color", "-U3", "--format=", sha, "--", rel])
        .await
        .map(|out| parse_unified_diff(&out))
        .unwrap_or_default();
    diff_lines.truncate(MAX_DIFF_LINES);
    Ok(GitCommitDiffResult { files, diff_lines })
}
