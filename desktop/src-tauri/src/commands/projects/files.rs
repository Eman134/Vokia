use std::collections::VecDeque;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::DbState;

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
// Sem consulta a varredura para cedo: basta uma folga sobre o limite para ordenar por profundidade.
const UNQUERIED_OVERSCAN: usize = 4;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListProjectFilesArgs {
    pub project_id: i64,
    pub query: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFileEntry {
    pub path: String,
    pub name: String,
}

struct ScoredFile {
    rank: u8,
    depth: usize,
    entry: ProjectFileEntry,
}

// Nome começando pela busca vale mais que nome contendo, que vale mais que o caminho contendo.
fn match_rank(query: &str, name: &str, path: &str) -> Option<u8> {
    let (name, path) = (name.to_lowercase(), path.to_lowercase());
    if name.starts_with(query) {
        Some(0)
    } else if name.contains(query) {
        Some(1)
    } else if path.contains(query) {
        Some(2)
    } else {
        None
    }
}

struct FileSearch<'a> {
    root: &'a Path,
    query: String,
    limit: usize,
    scored: Vec<ScoredFile>,
}

impl<'a> FileSearch<'a> {
    fn new(root: &'a Path, query: Option<&str>, limit: Option<usize>) -> Self {
        Self {
            root,
            query: query.map(str::trim).unwrap_or("").to_lowercase(),
            limit: limit.unwrap_or(DEFAULT_FILE_LIMIT).clamp(1, MAX_FILE_LIMIT),
            scored: Vec::new(),
        }
    }

    fn walk(mut self) -> Vec<ProjectFileEntry> {
        let mut queue = VecDeque::from([self.root.to_path_buf()]);
        let mut visited = 0usize;
        'dirs: while let Some(dir) = queue.pop_front() {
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
                let Ok(file_type) = entry.file_type() else {
                    continue;
                };
                let name = entry.file_name().to_string_lossy().into_owned();
                if file_type.is_dir() {
                    if !SKIP_DIRS.contains(&name.as_str()) {
                        queue.push_back(entry.path());
                    }
                } else if file_type.is_file() && !self.consider(&entry.path(), name) {
                    break 'dirs;
                }
            }
        }
        self.finish()
    }

    // Devolve false quando já há arquivos suficientes e a varredura pode parar.
    fn consider(&mut self, path: &Path, name: String) -> bool {
        let Ok(relative) = path.strip_prefix(self.root) else {
            return true;
        };
        let rel_path = relative.to_string_lossy().replace('\\', "/");
        let depth = rel_path.matches('/').count();
        let rank = if self.query.is_empty() {
            0
        } else {
            match match_rank(&self.query, &name, &rel_path) {
                Some(rank) => rank,
                None => return true,
            }
        };
        self.scored.push(ScoredFile {
            rank,
            depth,
            entry: ProjectFileEntry {
                path: rel_path,
                name,
            },
        });
        !(self.query.is_empty() && self.scored.len() >= self.limit * UNQUERIED_OVERSCAN)
    }

    fn finish(mut self) -> Vec<ProjectFileEntry> {
        self.scored.sort_by(|a, b| {
            a.rank
                .cmp(&b.rank)
                .then(a.depth.cmp(&b.depth))
                .then(a.entry.path.cmp(&b.entry.path))
        });
        self.scored
            .into_iter()
            .take(self.limit)
            .map(|scored| scored.entry)
            .collect()
    }
}

pub(crate) fn list_project_files_exec(
    app: &AppHandle,
    args: ListProjectFilesArgs,
) -> Result<Vec<ProjectFileEntry>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let project = db
        .project(args.project_id)
        .map_err(|error| error.to_string())?;
    let root = Path::new(project.path.trim());
    if project.path.trim().is_empty() || !root.is_dir() {
        return Ok(Vec::new());
    }
    Ok(FileSearch::new(root, args.query.as_deref(), args.limit).walk())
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
