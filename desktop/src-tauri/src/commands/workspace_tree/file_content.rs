use std::fs;
use std::io::Read;
use std::path::Path;

use anydoc::Format;
use serde::Serialize;

use super::git_parse::WorkspaceDiffLine;

pub(super) const MAX_DIFF_LINES: usize = 2000;
const PREFIX_READ_CAPACITY: usize = 64 * 1024;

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

pub(super) struct FileView {
    pub(super) relative_path: String,
    pub(super) absolute_path: String,
    pub(super) git_status: Option<String>,
    pub(super) diff_lines: Vec<WorkspaceDiffLine>,
}

impl WorkspaceFileContent {
    pub(super) fn diff_only(view: FileView) -> Self {
        Self::text(view, String::new(), 0, false)
    }

    pub(super) fn binary(relative_path: String, absolute_path: String, size_bytes: u64) -> Self {
        let view = FileView { relative_path, absolute_path, git_status: None, diff_lines: Vec::new() };
        Self { is_binary: true, ..Self::text(view, String::new(), size_bytes, false) }
    }

    // Texto compactado é sempre o de arquivo grande demais para editar.
    pub(super) fn text(view: FileView, content: String, size_bytes: u64, compacted: bool) -> Self {
        let mut diff_lines = view.diff_lines;
        diff_lines.truncate(MAX_DIFF_LINES);
        Self {
            relative_path: view.relative_path,
            absolute_path: view.absolute_path,
            content,
            preview_markdown: None,
            is_binary: false,
            too_large: compacted,
            compacted,
            size_bytes,
            git_status: view.git_status,
            diff_lines,
        }
    }
}


pub(super) fn read_prefix_bytes(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut buf = Vec::with_capacity(limit.min(PREFIX_READ_CAPACITY));
    file.take(limit as u64)
        .read_to_end(&mut buf)
        .map_err(|error| error.to_string())?;
    Ok(buf)
}

pub(super) fn compact_text(text: String, max_bytes: usize) -> (String, bool) {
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

pub(super) async fn extract_document_markdown(path: &Path) -> Option<String> {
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
