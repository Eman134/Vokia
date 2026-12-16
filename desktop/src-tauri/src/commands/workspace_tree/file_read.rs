use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::access::{clean_display_path, WorkspaceRoot};
use super::file_content::{
    compact_text, extract_document_markdown, read_prefix_bytes, FileView, WorkspaceFileContent,
};
use super::file_diff::{read_file_diff, read_ref_diff};
use super::git_parse::{clean_git_ref, WorkspaceDiffLine};

const MAX_EDITABLE_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_COMPACTED_PREVIEW_BYTES: usize = 512 * 1024;
const MAX_PREVIEW_DOC_BYTES: u64 = 25 * 1024 * 1024;
const DOCUMENT_PREVIEW_EXTS: [&str; 13] = [
    "ppt", "pptx", "pps", "ppsx", "odp", "doc", "docx", "xls", "xlsx", "xlsb", "ods", "odt", "rtf",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReadWorkspaceFileArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    pub relative_path: String,
    #[serde(default)]
    pub base_ref: Option<String>,
    #[serde(default)]
    pub target_ref: Option<String>,
}

pub(crate) async fn read_workspace_file_exec(
    app: &AppHandle,
    args: ReadWorkspaceFileArgs,
) -> Result<WorkspaceFileContent, String> {
    let root = WorkspaceRoot::authorize(app, args.project_id, args.root_path.as_deref())?;
    let base_ref = clean_git_ref(root.locale, args.base_ref.as_deref())?;
    let target_ref = clean_git_ref(root.locale, args.target_ref.as_deref())?;
    let target = root.join(Some(&args.relative_path))?;

    if base_ref.is_some() || target_ref.is_some() {
        return read_ref_view(&root, &target, base_ref, target_ref).await;
    }
    if fs::metadata(&target).is_err() {
        if let Some(view) = read_missing_view(&root, &target).await? {
            return Ok(view);
        }
    }
    let path = root.existing(&target)?;
    let _ = app.asset_protocol_scope().allow_file(&path);
    let relative_path = root.relative_of(&path)?;
    let absolute_path = clean_display_path(&path);
    FileReader { root: &root, path, relative_path, absolute_path }.read().await
}

async fn read_ref_view(
    root: &WorkspaceRoot,
    target: &Path,
    base_ref: Option<&str>,
    target_ref: Option<&str>,
) -> Result<WorkspaceFileContent, String> {
    let relative_path = root.relative_of(target)?;
    let (git_status, mut diff_lines) = read_ref_diff(root, &relative_path, base_ref, target_ref).await;
    if diff_lines.is_empty() && target_ref.is_none() {
        if let Some(lines) = worktree_fallback_diff(root, target, &relative_path).await {
            diff_lines = lines;
        }
    }
    let absolute_path = clean_display_path(target);
    Ok(WorkspaceFileContent::diff_only(FileView { relative_path, absolute_path, git_status, diff_lines }))
}

// Sem diff contra a ref, o arquivo ainda pode ter mudanças não commitadas na árvore de trabalho.
async fn worktree_fallback_diff(
    root: &WorkspaceRoot,
    target: &Path,
    relative_path: &str,
) -> Option<Vec<WorkspaceDiffLine>> {
    let bytes = fs::read(target)
        .ok()
        .filter(|bytes| !bytes.contains(&0) && bytes.len() <= MAX_EDITABLE_FILE_BYTES as usize)?;
    let (_, lines) = read_file_diff(root, relative_path, &String::from_utf8_lossy(&bytes)).await;
    (!lines.is_empty()).then_some(lines)
}

// Arquivo apagado do disco ainda aparece no git como removido; só ele merece resposta em vez de erro.
async fn read_missing_view(root: &WorkspaceRoot, target: &Path) -> Result<Option<WorkspaceFileContent>, String> {
    let relative_path = root.relative_of(target)?;
    let (git_status, diff_lines) = read_file_diff(root, &relative_path, "").await;
    if diff_lines.is_empty() && git_status.is_none() {
        return Ok(None);
    }
    let absolute_path = clean_display_path(target);
    Ok(Some(WorkspaceFileContent::diff_only(FileView { relative_path, absolute_path, git_status, diff_lines })))
}

struct FileReader<'a> {
    root: &'a WorkspaceRoot,
    path: PathBuf,
    relative_path: String,
    absolute_path: String,
}

impl FileReader<'_> {
    async fn read(self) -> Result<WorkspaceFileContent, String> {
        let metadata = fs::metadata(&self.path).map_err(|error| error.to_string())?;
        if metadata.is_dir() {
            return Ok(WorkspaceFileContent::diff_only(self.view("").await));
        }
        let size_bytes = metadata.len();
        if self.is_document() {
            return Ok(self.document(size_bytes).await);
        }
        if size_bytes > MAX_EDITABLE_FILE_BYTES {
            return self.oversized(size_bytes).await;
        }
        self.editable(size_bytes).await
    }

    async fn view(self, content: &str) -> FileView {
        let (git_status, diff_lines) = read_file_diff(self.root, &self.relative_path, content).await;
        FileView { relative_path: self.relative_path, absolute_path: self.absolute_path, git_status, diff_lines }
    }

    fn is_document(&self) -> bool {
        self.path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|ext| DOCUMENT_PREVIEW_EXTS.contains(&ext.to_lowercase().as_str()))
    }

    async fn document(self, size_bytes: u64) -> WorkspaceFileContent {
        let raw_markdown = if size_bytes <= MAX_PREVIEW_DOC_BYTES {
            extract_document_markdown(&self.path).await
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
        let view = self.view("").await;
        WorkspaceFileContent {
            preview_markdown,
            is_binary: true,
            too_large,
            compacted,
            ..WorkspaceFileContent::text(view, String::new(), size_bytes, false)
        }
    }

    async fn oversized(self, size_bytes: u64) -> Result<WorkspaceFileContent, String> {
        let sample = read_prefix_bytes(&self.path, MAX_COMPACTED_PREVIEW_BYTES)?;
        if sample.contains(&0) {
            return Ok(WorkspaceFileContent::binary(self.relative_path, self.absolute_path, size_bytes));
        }
        let (content, _) = compact_text(String::from_utf8_lossy(&sample).into_owned(), MAX_COMPACTED_PREVIEW_BYTES);
        Ok(WorkspaceFileContent::text(self.view("").await, content, size_bytes, true))
    }

    async fn editable(self, size_bytes: u64) -> Result<WorkspaceFileContent, String> {
        let bytes = fs::read(&self.path).map_err(|error| error.to_string())?;
        if bytes.contains(&0) {
            return Ok(WorkspaceFileContent::binary(self.relative_path, self.absolute_path, size_bytes));
        }
        let content = String::from_utf8_lossy(&bytes).into_owned();
        let view = self.view(&content).await;
        Ok(WorkspaceFileContent::text(view, content, size_bytes, false))
    }
}
