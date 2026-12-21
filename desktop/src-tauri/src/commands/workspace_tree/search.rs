use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::access::WorkspaceRoot;

const EXCLUDED_DIRS: [&str; 10] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".maestri",
    ".vokia",
    ".venv",
    "__pycache__",
    ".next",
];
const MAX_FILE_BYTES: u64 = 512 * 1024;
const MAX_SCANNED_FILES: usize = 4_000;
const MAX_MATCHES_PER_FILE: usize = 3;
const DEFAULT_MAX_RESULTS: usize = 60;
const HARD_MAX_RESULTS: usize = 100;
const MAX_SNIPPET_CHARS: usize = 120;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SearchWorkspaceFilesArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    pub query: String,
    #[serde(default)]
    pub max_results: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceSearchMatch {
    pub relative_path: String,
    pub name: String,
    pub match_kind: &'static str,
    pub line_number: Option<usize>,
    pub snippet: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceSearchReport {
    pub matches: Vec<String>,
    pub truncated: bool,
    pub scan_limit_reached: bool,
    pub scanned_files: usize,
    pub skipped_files: usize,
}

impl WorkspaceSearchMatch {
    fn compact(&self) -> String {
        match (self.line_number, &self.snippet) {
            (Some(line), Some(snippet)) => format!("{}:{line}: {snippet}", self.relative_path),
            _ => self.relative_path.clone(),
        }
    }
}

#[derive(Default)]
struct SearchStats {
    truncated: bool,
    scan_limit_reached: bool,
    scanned_files: usize,
    skipped_files: usize,
}

#[derive(PartialEq, Eq)]
enum ContentScan {
    Searched,
    Skipped,
}

pub(crate) async fn search_workspace_files_exec(
    app: &AppHandle,
    args: SearchWorkspaceFilesArgs,
) -> Result<Vec<WorkspaceSearchMatch>, String> {
    Ok(run_search(app, args).await?.0)
}

pub(crate) async fn search_code_exec(
    app: &AppHandle,
    args: SearchWorkspaceFilesArgs,
) -> Result<WorkspaceSearchReport, String> {
    let (matches, stats) = run_search(app, args).await?;
    Ok(WorkspaceSearchReport {
        matches: matches.iter().map(WorkspaceSearchMatch::compact).collect(),
        truncated: stats.truncated,
        scan_limit_reached: stats.scan_limit_reached,
        scanned_files: stats.scanned_files,
        skipped_files: stats.skipped_files,
    })
}

async fn run_search(
    app: &AppHandle,
    args: SearchWorkspaceFilesArgs,
) -> Result<(Vec<WorkspaceSearchMatch>, SearchStats), String> {
    let query = args.query.trim().to_string();
    if query.is_empty() {
        return Ok((Vec::new(), SearchStats::default()));
    }
    let root = WorkspaceRoot::authorize(app, args.project_id, args.root_path.as_deref())?;
    let max_results = args
        .max_results
        .unwrap_or(DEFAULT_MAX_RESULTS)
        .clamp(1, HARD_MAX_RESULTS);

    tokio::task::spawn_blocking(move || search_in_root(&root, &query, max_results))
        .await
        .map_err(|err| err.to_string())?
}

fn search_in_root(
    root: &WorkspaceRoot,
    query: &str,
    max_results: usize,
) -> Result<(Vec<WorkspaceSearchMatch>, SearchStats), String> {
    let needle = query.to_lowercase();
    let mut name_matches = Vec::new();
    let mut content_matches = Vec::new();
    let mut stack = vec![root.path.clone()];
    let mut scanned_files = 0usize;
    let mut stats = SearchStats::default();

    while let Some(dir) = stack.pop() {
        if scanned_files >= MAX_SCANNED_FILES {
            stats.scan_limit_reached = true;
            break;
        }
        if name_matches.len() + content_matches.len() >= max_results * 2 {
            stats.truncated = true;
            break;
        }
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        let mut entries: Vec<_> = read_dir.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());

        for entry in entries {
            let file_name = entry.file_name().to_string_lossy().into_owned();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let entry_path = entry.path();
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                if EXCLUDED_DIRS.contains(&file_name.as_str()) {
                    continue;
                }
                stack.push(entry_path);
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            scanned_files += 1;
            if scanned_files > MAX_SCANNED_FILES {
                scanned_files = MAX_SCANNED_FILES;
                stats.scan_limit_reached = true;
                break;
            }
            let Ok(relative_path) = root.relative_of(&entry_path) else {
                continue;
            };

            let name_hit = relative_path.to_lowercase().contains(&needle);
            if name_hit && name_matches.len() >= max_results {
                stats.truncated = true;
            }
            if name_hit && name_matches.len() < max_results {
                name_matches.push(WorkspaceSearchMatch {
                    relative_path: relative_path.clone(),
                    name: file_name.clone(),
                    match_kind: "filename",
                    line_number: None,
                    snippet: None,
                });
            }

            if content_matches.len() >= max_results {
                stats.truncated = true;
                continue;
            }
            let outcome = search_file_content(
                &entry_path,
                &relative_path,
                &file_name,
                &needle,
                max_results,
                &mut content_matches,
            );
            if outcome == ContentScan::Skipped {
                stats.skipped_files += 1;
            }
        }
    }

    let mut results = name_matches;
    for item in content_matches {
        if results.len() >= max_results {
            stats.truncated = true;
            break;
        }
        results.push(item);
    }
    stats.scanned_files = scanned_files;
    Ok((results, stats))
}

fn search_file_content(
    path: &Path,
    relative_path: &str,
    file_name: &str,
    needle: &str,
    max_results: usize,
    out: &mut Vec<WorkspaceSearchMatch>,
) -> ContentScan {
    let Ok(meta) = fs::metadata(path) else {
        return ContentScan::Skipped;
    };
    if meta.len() == 0 {
        return ContentScan::Searched;
    }
    if meta.len() > MAX_FILE_BYTES {
        return ContentScan::Skipped;
    }
    let Ok(bytes) = fs::read(path) else {
        return ContentScan::Skipped;
    };
    let sample_len = bytes.len().min(1024);
    if bytes[..sample_len].contains(&0) {
        return ContentScan::Skipped;
    }
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return ContentScan::Skipped;
    };

    let mut file_hits = 0usize;
    for (idx, line) in text.lines().enumerate() {
        if line.to_lowercase().contains(needle) {
            out.push(WorkspaceSearchMatch {
                relative_path: relative_path.to_string(),
                name: file_name.to_string(),
                match_kind: "content",
                line_number: Some(idx + 1),
                snippet: Some(build_snippet(line)),
            });
            file_hits += 1;
            if file_hits >= MAX_MATCHES_PER_FILE || out.len() >= max_results {
                break;
            }
        }
    }
    ContentScan::Searched
}

fn build_snippet(line: &str) -> String {
    let trimmed = line.trim();
    if trimmed.chars().count() <= MAX_SNIPPET_CHARS {
        return trimmed.to_string();
    }
    let mut result: String = trimmed.chars().take(MAX_SNIPPET_CHARS).collect();
    result.push('…');
    result
}
