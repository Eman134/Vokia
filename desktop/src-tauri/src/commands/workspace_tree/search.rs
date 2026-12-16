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

pub(crate) async fn search_workspace_files_exec(
    app: &AppHandle,
    args: SearchWorkspaceFilesArgs,
) -> Result<Vec<WorkspaceSearchMatch>, String> {
    let query = args.query.trim().to_string();
    if query.is_empty() {
        return Ok(Vec::new());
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
) -> Result<Vec<WorkspaceSearchMatch>, String> {
    let needle = query.to_lowercase();
    let mut name_matches = Vec::new();
    let mut content_matches = Vec::new();
    let mut stack = vec![root.path.clone()];
    let mut scanned_files = 0usize;

    while let Some(dir) = stack.pop() {
        if scanned_files >= MAX_SCANNED_FILES
            || name_matches.len() + content_matches.len() >= max_results * 2
        {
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
                break;
            }
            let Ok(relative_path) = root.relative_of(&entry_path) else {
                continue;
            };

            let name_hit = relative_path.to_lowercase().contains(&needle);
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
                continue;
            }
            search_file_content(
                &entry_path,
                &relative_path,
                &file_name,
                &needle,
                max_results,
                &mut content_matches,
            );
        }
    }

    let mut results = name_matches;
    for item in content_matches {
        if results.len() >= max_results {
            break;
        }
        results.push(item);
    }
    Ok(results)
}

fn search_file_content(
    path: &Path,
    relative_path: &str,
    file_name: &str,
    needle: &str,
    max_results: usize,
    out: &mut Vec<WorkspaceSearchMatch>,
) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if meta.len() == 0 || meta.len() > MAX_FILE_BYTES {
        return;
    }
    let Ok(bytes) = fs::read(path) else {
        return;
    };
    let sample_len = bytes.len().min(1024);
    if bytes[..sample_len].contains(&0) {
        return;
    }
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return;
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
