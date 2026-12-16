use std::fs;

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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListWorkspaceDirArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    #[serde(default)]
    pub relative_path: Option<String>,
    #[serde(default)]
    pub show_hidden: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceDirEntry {
    pub name: String,
    pub relative_path: String,
    pub is_dir: bool,
}

pub(crate) fn list_workspace_dir_exec(
    app: &AppHandle,
    args: ListWorkspaceDirArgs,
) -> Result<Vec<WorkspaceDirEntry>, String> {
    let root = WorkspaceRoot::authorize(app, args.project_id, args.root_path.as_deref())?;
    let canonical_target = root.existing(&root.join(args.relative_path.as_deref())?)?;

    let mut entries = Vec::new();
    let read_dir = fs::read_dir(&canonical_target).map_err(|error| error.to_string())?;
    for entry in read_dir.flatten() {
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if file_name == ".git" {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let is_dir = file_type.is_dir();
        if !args.show_hidden && is_dir && EXCLUDED_DIRS.contains(&file_name.as_str()) {
            continue;
        }
        let entry_path = entry.path();
        if let Ok(canonical_entry) = fs::canonicalize(&entry_path) {
            if !canonical_entry.starts_with(&root.path) {
                continue;
            }
        }
        let relative_path = root.relative_of(&entry_path)?;
        entries.push(WorkspaceDirEntry {
            name: file_name,
            relative_path,
            is_dir,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(entries)
}
