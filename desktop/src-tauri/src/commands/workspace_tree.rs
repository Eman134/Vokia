use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use anydoc::Format;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use super::artifacts::spawn_os_open;

use crate::claude::base_command;
use crate::db::DbState;
use crate::i18n::{locale_from_app, tr};
use crate::projects::worktree;

pub(crate) const WORKSPACE_TREE_CHANGED_EVENT: &str = "workspace:tree-changed";
const MAX_EDITABLE_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_COMPACTED_PREVIEW_BYTES: usize = 512 * 1024;
const MAX_DIFF_LINES: usize = 2000;
const MAX_PREVIEW_DOC_BYTES: u64 = 25 * 1024 * 1024;
const DOCUMENT_PREVIEW_EXTS: [&str; 13] = [
    "ppt", "pptx", "pps", "ppsx", "odp", "doc", "docx", "xls", "xlsx", "xlsb", "ods", "odt", "rtf",
];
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceGitStatusArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReadWorkspaceFileArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    pub relative_path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WriteWorkspaceFileArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    pub relative_path: String,
    pub content: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceDirEntry {
    pub name: String,
    pub relative_path: String,
    pub is_dir: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceGitEntry {
    pub path: String,
    pub status: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceGitStatus {
    pub is_git_repo: bool,
    pub branch: Option<String>,
    pub entries: Vec<WorkspaceGitEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceDiffLine {
    pub kind: String,
    pub text: String,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceFileContent {
    pub relative_path: String,
    pub absolute_path: String,
    pub content: String,
    pub preview_markdown: Option<String>,
    pub is_binary: bool,
    pub too_large: bool,
    pub compacted: bool,
    pub size_bytes: u64,
    pub git_status: Option<String>,
    pub diff_lines: Vec<WorkspaceDiffLine>,
}

fn resolve_authorized_root(
    app: &AppHandle,
    project_id: i64,
    requested_root: Option<&str>,
) -> Result<PathBuf, String> {
    let locale = locale_from_app(app);
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    let project = db
        .project(project_id)
        .map_err(|error| error.to_string())?;
    let project_path = project.path.trim();
    if project_path.is_empty() {
        return Err(tr(
            locale,
            "Projeto sem pasta local configurada.",
            "Project has no local folder configured.",
        )
        .to_string());
    }
    let canonical_project = fs::canonicalize(project_path).map_err(|error| error.to_string())?;
    let Some(raw_root) = requested_root.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(canonical_project);
    };
    let canonical_requested = fs::canonicalize(raw_root).map_err(|error| error.to_string())?;
    if canonical_requested == canonical_project {
        return Ok(canonical_requested);
    }
    if let Ok(data_dir) = app.path().app_data_dir() {
        let worktrees_dir = worktree::project_worktrees_dir(&data_dir, project_id);
        if let Ok(canonical_worktrees) = fs::canonicalize(&worktrees_dir) {
            if canonical_requested.starts_with(&canonical_worktrees) {
                return Ok(canonical_requested);
            }
        }
    }
    if let Ok(snapshot) = db.list_backlog(project_id) {
        let allowed_worktree = snapshot.items.into_iter().any(|item| {
            item.worktree_path
                .as_deref()
                .and_then(|path| fs::canonicalize(path).ok())
                .is_some_and(|path| path == canonical_requested)
        });
        if allowed_worktree {
            return Ok(canonical_requested);
        }
    }
    Err(tr(
        locale,
        "Pasta fora do escopo do projeto selecionado.",
        "Folder is outside the selected project scope.",
    )
    .to_string())
}

fn resolve_relative_path(root: &Path, relative: Option<&str>) -> Result<PathBuf, String> {
    let clean = relative.unwrap_or("").trim();
    if clean.is_empty() {
        return Ok(root.to_path_buf());
    }
    let rel_path = Path::new(clean);
    if rel_path.is_absolute() {
        return Err("Caminho relativo inválido.".to_string());
    }
    let mut joined = root.to_path_buf();
    for component in rel_path.components() {
        match component {
            Component::Normal(part) => joined.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err("Caminho fora da raiz do workspace.".to_string());
            }
        }
    }
    Ok(joined)
}

fn ensure_inside_root(root: &Path, target: &Path) -> Result<PathBuf, String> {
    let canonical = fs::canonicalize(target).map_err(|error| error.to_string())?;
    if !canonical.starts_with(root) {
        return Err("Caminho fora da raiz do workspace.".to_string());
    }
    Ok(canonical)
}

fn normalize_relative(root: &Path, target: &Path) -> Result<String, String> {
    let rel = target
        .strip_prefix(root)
        .map_err(|_| "Caminho fora da raiz do workspace.".to_string())?;
    Ok(rel
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/"))
}

pub(crate) fn list_workspace_dir_exec(
    app: &AppHandle,
    args: ListWorkspaceDirArgs,
) -> Result<Vec<WorkspaceDirEntry>, String> {
    let root = resolve_authorized_root(app, args.project_id, args.root_path.as_deref())?;
    let target = resolve_relative_path(&root, args.relative_path.as_deref())?;
    let canonical_target = ensure_inside_root(&root, &target)?;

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
            if !canonical_entry.starts_with(&root) {
                continue;
            }
        }
        let relative_path = normalize_relative(&root, &entry_path)?;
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

pub(crate) async fn workspace_git_status_exec(
    app: &AppHandle,
    args: WorkspaceGitStatusArgs,
) -> Result<WorkspaceGitStatus, String> {
    let root = resolve_authorized_root(app, args.project_id, args.root_path.as_deref())?;
    let Ok(git) = which::which("git") else {
        return Ok(WorkspaceGitStatus {
            is_git_repo: false,
            branch: None,
            entries: Vec::new(),
        });
    };

    let branch_out = base_command(&git)
        .args(["-C", &root.to_string_lossy(), "rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .await
        .map_err(|error| error.to_string())?;
    if !branch_out.status.success() {
        return Ok(WorkspaceGitStatus {
            is_git_repo: false,
            branch: None,
            entries: Vec::new(),
        });
    }
    let branch = Some(String::from_utf8_lossy(&branch_out.stdout).trim().to_string())
        .filter(|value| !value.is_empty());

    let status_out = base_command(&git)
        .args([
            "-C",
            &root.to_string_lossy(),
            "status",
            "--porcelain=v1",
            "-z",
            "-uall",
        ])
        .output()
        .await
        .map_err(|error| error.to_string())?;
    if !status_out.status.success() {
        return Ok(WorkspaceGitStatus {
            is_git_repo: false,
            branch,
            entries: Vec::new(),
        });
    }

    Ok(WorkspaceGitStatus {
        is_git_repo: true,
        branch,
        entries: parse_porcelain_z(&status_out.stdout),
    })
}

pub(crate) async fn read_workspace_file_exec(
    app: &AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<WorkspaceFileContent, String> {
    let root = resolve_authorized_root(app, args.project_id, args.root_path.as_deref())?;
    let target = resolve_relative_path(&root, Some(&args.relative_path))?;
    let canonical_target = ensure_inside_root(&root, &target)?;
    let relative_path = normalize_relative(&root, &canonical_target)?;
    let absolute_path = clean_display_path(&canonical_target);
    let _ = app.asset_protocol_scope().allow_file(&canonical_target);

    let metadata = fs::metadata(&canonical_target).map_err(|error| error.to_string())?;
    if metadata.is_dir() {
        let (git_status, mut diff_lines) = read_file_diff(&root, &relative_path, "").await;
        diff_lines.truncate(MAX_DIFF_LINES);
        return Ok(WorkspaceFileContent {
            relative_path,
            absolute_path,
            content: String::new(),
            preview_markdown: None,
            is_binary: false,
            too_large: false,
            compacted: false,
            size_bytes: 0,
            git_status,
            diff_lines,
        });
    }
    let size_bytes = metadata.len();
    let ext = canonical_target
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_lowercase())
        .unwrap_or_default();

    if DOCUMENT_PREVIEW_EXTS.contains(&ext.as_str()) {
        let raw_markdown = if size_bytes <= MAX_PREVIEW_DOC_BYTES {
            extract_document_markdown(&canonical_target).await
        } else {
            None
        };
        let (preview_markdown, compacted) = match raw_markdown {
            Some(text) => {
                let (trimmed, was_compacted) = compact_text(text, MAX_COMPACTED_PREVIEW_BYTES);
                (Some(trimmed), was_compacted)
            }
            None => (None, false),
        };
        let too_large = size_bytes > MAX_PREVIEW_DOC_BYTES && preview_markdown.is_none();
        let (git_status, diff_lines) = read_file_diff(&root, &relative_path, "").await;
        return Ok(WorkspaceFileContent {
            relative_path,
            absolute_path,
            content: String::new(),
            preview_markdown,
            is_binary: true,
            too_large,
            compacted,
            size_bytes,
            git_status,
            diff_lines,
        });
    }

    if size_bytes > MAX_EDITABLE_FILE_BYTES {
        let sample = read_prefix_bytes(&canonical_target, MAX_COMPACTED_PREVIEW_BYTES)?;
        if sample.contains(&0) {
            return Ok(WorkspaceFileContent {
                relative_path,
                absolute_path,
                content: String::new(),
                preview_markdown: None,
                is_binary: true,
                too_large: false,
                compacted: false,
                size_bytes,
                git_status: None,
                diff_lines: Vec::new(),
            });
        }
        let (content, _) = compact_text(
            String::from_utf8_lossy(&sample).into_owned(),
            MAX_COMPACTED_PREVIEW_BYTES,
        );
        let (git_status, mut diff_lines) = read_file_diff(&root, &relative_path, "").await;
        diff_lines.truncate(MAX_DIFF_LINES);
        return Ok(WorkspaceFileContent {
            relative_path,
            absolute_path,
            content,
            preview_markdown: None,
            is_binary: false,
            too_large: true,
            compacted: true,
            size_bytes,
            git_status,
            diff_lines,
        });
    }

    let bytes = fs::read(&canonical_target).map_err(|error| error.to_string())?;
    if bytes.contains(&0) {
        return Ok(WorkspaceFileContent {
            relative_path,
            absolute_path,
            content: String::new(),
            preview_markdown: None,
            is_binary: true,
            too_large: false,
            compacted: false,
            size_bytes,
            git_status: None,
            diff_lines: Vec::new(),
        });
    }

    let content = String::from_utf8_lossy(&bytes).into_owned();
    let (git_status, mut diff_lines) = read_file_diff(&root, &relative_path, &content).await;
    diff_lines.truncate(MAX_DIFF_LINES);

    Ok(WorkspaceFileContent {
        relative_path,
        absolute_path,
        content,
        preview_markdown: None,
        is_binary: false,
        too_large: false,
        compacted: false,
        size_bytes,
        git_status,
        diff_lines,
    })
}

pub(crate) fn write_workspace_file_exec(
    app: &AppHandle,
    args: WriteWorkspaceFileArgs,
) -> Result<(), String> {
    let root = resolve_authorized_root(app, args.project_id, args.root_path.as_deref())?;
    let target = resolve_relative_path(&root, Some(&args.relative_path))?;
    let canonical_target = ensure_inside_root(&root, &target)?;
    fs::write(&canonical_target, args.content.as_bytes()).map_err(|error| error.to_string())?;
    let _ = app.emit(WORKSPACE_TREE_CHANGED_EVENT, ());
    Ok(())
}

async fn read_file_diff(
    root: &Path,
    relative_path: &str,
    content: &str,
) -> (Option<String>, Vec<WorkspaceDiffLine>) {
    let Ok(git) = which::which("git") else {
        return (None, Vec::new());
    };
    let root_str = root.to_string_lossy().into_owned();
    let status_out = base_command(&git)
        .args(["-C", &root_str, "status", "--porcelain=v1", "-z", "--", relative_path])
        .output()
        .await
        .ok();
    let file_status = status_out
        .as_ref()
        .filter(|out| out.status.success())
        .and_then(|out| parse_porcelain_z(&out.stdout).into_iter().next())
        .map(|entry| entry.status);

    if file_status.as_deref() == Some("untracked") {
        let lines = content
            .lines()
            .enumerate()
            .map(|(idx, line)| WorkspaceDiffLine {
                kind: "add".to_string(),
                text: line.to_string(),
                old_line: None,
                new_line: Some((idx + 1) as u32),
            })
            .collect();
        return (file_status, lines);
    }

    let diff_out = base_command(&git)
        .args(["-C", &root_str, "diff", "--no-color", "-U3", "HEAD", "--", relative_path])
        .output()
        .await
        .ok();
    let raw_diff = match diff_out {
        Some(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        _ => {
            let fallback = base_command(&git)
                .args(["-C", &root_str, "diff", "--no-color", "-U3", "--", relative_path])
                .output()
                .await
                .ok();
            fallback
                .filter(|out| out.status.success())
                .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
                .unwrap_or_default()
        }
    };

    (file_status, parse_unified_diff(&raw_diff))
}

fn parse_porcelain_z(stdout: &[u8]) -> Vec<WorkspaceGitEntry> {
    let mut entries = HashMap::<String, String>::new();
    let mut parts = stdout.split(|byte| *byte == 0);
    while let Some(raw) = parts.next() {
        if raw.len() < 4 {
            continue;
        }
        let x = raw[0] as char;
        let y = raw[1] as char;
        let path = String::from_utf8_lossy(&raw[3..]).replace('\\', "/");
        if x == 'R' || x == 'C' || y == 'R' || y == 'C' {
            let _ = parts.next();
        }
        let status = classify_porcelain_status(x, y);
        entries.insert(path, status.to_string());
    }
    let mut result: Vec<WorkspaceGitEntry> = entries
        .into_iter()
        .map(|(path, status)| WorkspaceGitEntry { path, status })
        .collect();
    result.sort_by(|a, b| a.path.cmp(&b.path));
    result
}

fn classify_porcelain_status(x: char, y: char) -> &'static str {
    if x == '?' && y == '?' {
        "untracked"
    } else if x == 'D' || y == 'D' {
        "deleted"
    } else if x == 'A' || y == 'A' {
        "added"
    } else if x == 'R' || y == 'R' {
        "renamed"
    } else {
        "modified"
    }
}

fn parse_unified_diff(raw: &str) -> Vec<WorkspaceDiffLine> {
    let mut lines = Vec::new();
    let mut in_hunk = false;
    let mut old_line: u32 = 0;
    let mut new_line: u32 = 0;

    for line in raw.lines() {
        if line.starts_with("@@") {
            in_hunk = true;
            if let Some((o, n)) = parse_hunk_header(line) {
                old_line = o;
                new_line = n;
            }
            lines.push(WorkspaceDiffLine {
                kind: "hunk".to_string(),
                text: line.to_string(),
                old_line: None,
                new_line: None,
            });
            continue;
        }
        if !in_hunk {
            continue;
        }
        if let Some(rest) = line.strip_prefix('+') {
            lines.push(WorkspaceDiffLine {
                kind: "add".to_string(),
                text: rest.to_string(),
                old_line: None,
                new_line: Some(new_line),
            });
            new_line += 1;
        } else if let Some(rest) = line.strip_prefix('-') {
            lines.push(WorkspaceDiffLine {
                kind: "del".to_string(),
                text: rest.to_string(),
                old_line: Some(old_line),
                new_line: None,
            });
            old_line += 1;
        } else if let Some(rest) = line.strip_prefix(' ') {
            lines.push(WorkspaceDiffLine {
                kind: "ctx".to_string(),
                text: rest.to_string(),
                old_line: Some(old_line),
                new_line: Some(new_line),
            });
            old_line += 1;
            new_line += 1;
        }
    }
    lines
}

fn parse_hunk_header(header: &str) -> Option<(u32, u32)> {
    let inner = header.strip_prefix("@@ ")?.split(" @@").next()?;
    let mut parts = inner.split_whitespace();
    let old_part = parts.next()?.strip_prefix('-')?;
    let new_part = parts.next()?.strip_prefix('+')?;
    let old_start = old_part.split(',').next()?.parse::<u32>().ok()?;
    let new_start = new_part.split(',').next()?.parse::<u32>().ok()?;
    Some((old_start, new_start))
}

pub(crate) fn open_workspace_file_exec(
    app: &AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<(), String> {
    let root = resolve_authorized_root(app, args.project_id, args.root_path.as_deref())?;
    let target = resolve_relative_path(&root, Some(&args.relative_path))?;
    let canonical_target = ensure_inside_root(&root, &target)?;
    spawn_os_open(&canonical_target, false)
}

pub(crate) fn reveal_workspace_file_exec(
    app: &AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<(), String> {
    let root = resolve_authorized_root(app, args.project_id, args.root_path.as_deref())?;
    let target = resolve_relative_path(&root, Some(&args.relative_path))?;
    let canonical_target = ensure_inside_root(&root, &target)?;
    spawn_os_open(&canonical_target, true)
}

fn clean_display_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

fn read_prefix_bytes(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut buf = Vec::with_capacity(limit.min(64 * 1024));
    file.take(limit as u64)
        .read_to_end(&mut buf)
        .map_err(|error| error.to_string())?;
    Ok(buf)
}

fn compact_text(text: String, max_bytes: usize) -> (String, bool) {
    if text.len() <= max_bytes {
        return (text, false);
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    if let Some(newline) = text[..end].rfind('\n') {
        if newline > 0 {
            end = newline;
        }
    }
    (text[..end].to_string(), true)
}

async fn extract_document_markdown(path: &Path) -> Option<String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let bytes = fs::read(&path).ok()?;
        let format = Format::from_bytes(&bytes).or_else(|| Format::from_path(&path))?;
        anydoc::to_markdown_bytes(&bytes, format).ok()
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
pub fn list_workspace_dir(
    app: AppHandle,
    args: ListWorkspaceDirArgs,
) -> Result<Vec<WorkspaceDirEntry>, String> {
    list_workspace_dir_exec(&app, args)
}

#[tauri::command]
pub async fn workspace_git_status(
    app: AppHandle,
    args: WorkspaceGitStatusArgs,
) -> Result<WorkspaceGitStatus, String> {
    workspace_git_status_exec(&app, args).await
}

#[tauri::command]
pub async fn read_workspace_file(
    app: AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<WorkspaceFileContent, String> {
    read_workspace_file_exec(&app, args).await
}

#[tauri::command]
pub fn write_workspace_file(
    app: AppHandle,
    args: WriteWorkspaceFileArgs,
) -> Result<(), String> {
    write_workspace_file_exec(&app, args)
}

#[tauri::command]
pub fn open_workspace_file(
    app: AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<(), String> {
    open_workspace_file_exec(&app, args)
}

#[tauri::command]
pub fn reveal_workspace_file(
    app: AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<(), String> {
    reveal_workspace_file_exec(&app, args)
}

#[cfg(test)]
mod tests {
    use super::{parse_hunk_header, parse_porcelain_z, parse_unified_diff, resolve_relative_path};
    use std::path::Path;

    #[test]
    fn bloqueia_path_traversal_fora_da_raiz() {
        let root = Path::new("C:/repo");
        assert!(resolve_relative_path(root, Some("../segredo.txt")).is_err());
        assert!(resolve_relative_path(root, Some("src/main.rs")).is_ok());
    }

    #[test]
    fn interpreta_porcelain_z_com_espacos_e_untracked() {
        let raw = b" M src/app.ts\0?? novo arquivo.md\0A  added.rs\0";
        let parsed = parse_porcelain_z(raw);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].path, "added.rs");
        assert_eq!(parsed[0].status, "added");
        assert_eq!(parsed[1].path, "novo arquivo.md");
        assert_eq!(parsed[1].status, "untracked");
        assert_eq!(parsed[2].path, "src/app.ts");
        assert_eq!(parsed[2].status, "modified");
    }

    #[test]
    fn interpreta_unified_diff_com_numeros_de_linha() {
        let diff = "\
diff --git a/a.txt b/a.txt
--- a/a.txt
+++ b/a.txt
@@ -10,3 +10,3 @@
 ctx
-old
+new";
        assert_eq!(parse_hunk_header("@@ -10,3 +10,3 @@"), Some((10, 10)));
        let lines = parse_unified_diff(diff);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].kind, "hunk");
        assert_eq!(lines[1].kind, "ctx");
        assert_eq!(lines[1].old_line, Some(10));
        assert_eq!(lines[2].kind, "del");
        assert_eq!(lines[2].old_line, Some(11));
        assert_eq!(lines[3].kind, "add");
        assert_eq!(lines[3].new_line, Some(11));
    }
}
