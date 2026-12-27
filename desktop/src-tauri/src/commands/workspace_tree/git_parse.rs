use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::i18n::{self, Locale};

pub(super) const UNTRACKED: &str = "untracked";
pub(super) const DELETED: &str = "deleted";
pub(super) const ADDED: &str = "added";
pub(super) const RENAMED: &str = "renamed";
pub(super) const MODIFIED: &str = "modified";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceGitEntry {
    pub path: String,
    pub status: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceDiffLine {
    pub kind: String,
    pub text: String,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
}

impl WorkspaceDiffLine {
    fn new(kind: &str, text: &str, old_line: Option<u32>, new_line: Option<u32>) -> Self {
        Self { kind: kind.to_string(), text: text.to_string(), old_line, new_line }
    }

    pub(super) fn whole_file_added(content: &str) -> Vec<Self> {
        content
            .lines()
            .enumerate()
            .map(|(idx, line)| Self::new("add", line, None, Some((idx + 1) as u32)))
            .collect()
    }
}

pub(super) fn clean_git_ref(locale: Locale, raw: Option<&str>) -> Result<Option<&str>, String> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if trimmed.starts_with('-')
        || trimmed.contains("..")
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(i18n::text(locale, "commands.workspaceTree.invalidGitRef").to_string());
    }
    Ok(Some(trimmed))
}

pub(super) fn diff_range(base_ref: Option<&str>, target_ref: Option<&str>) -> Option<String> {
    match (base_ref, target_ref) {
        (Some(base), Some(target)) => Some(format!("{base}...{target}")),
        (Some(base), None) => Some(base.to_string()),
        (None, Some(target)) => Some(format!("HEAD...{target}")),
        (None, None) => None,
    }
}


pub(super) fn parse_name_status_z(stdout: &[u8]) -> Vec<WorkspaceGitEntry> {
    let mut entries = Vec::new();
    let mut parts = stdout.split(|byte| *byte == 0);
    while let Some(raw_status) = parts.next() {
        if raw_status.is_empty() {
            continue;
        }
        let code = String::from_utf8_lossy(raw_status);
        let first = code.chars().next().unwrap_or('M');
        let Some(raw_path) = parts.next() else {
            break;
        };
        let path = if first == 'R' || first == 'C' {
            let next = parts.next().unwrap_or(raw_path);
            String::from_utf8_lossy(next).replace('\\', "/")
        } else {
            String::from_utf8_lossy(raw_path).replace('\\', "/")
        };
        if path.is_empty() {
            continue;
        }
        let status = match first {
            'A' => ADDED,
            'D' => DELETED,
            'R' => RENAMED,
            _ => MODIFIED,
        };
        entries.push(WorkspaceGitEntry {
            path,
            status: status.to_string(),
        });
    }
    entries
}

pub(super) fn parse_porcelain_z(stdout: &[u8]) -> Vec<WorkspaceGitEntry> {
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
        UNTRACKED
    } else if x == 'D' || y == 'D' {
        DELETED
    } else if x == 'A' || y == 'A' {
        ADDED
    } else if x == 'R' || y == 'R' {
        RENAMED
    } else {
        MODIFIED
    }
}

pub(crate) fn parse_unified_diff(raw: &str) -> Vec<WorkspaceDiffLine> {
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
            lines.push(WorkspaceDiffLine::new("hunk", line, None, None));
            continue;
        }
        if !in_hunk {
            continue;
        }
        if let Some(rest) = line.strip_prefix('+') {
            lines.push(WorkspaceDiffLine::new("add", rest, None, Some(new_line)));
            new_line += 1;
        } else if let Some(rest) = line.strip_prefix('-') {
            lines.push(WorkspaceDiffLine::new("del", rest, Some(old_line), None));
            old_line += 1;
        } else if let Some(rest) = line.strip_prefix(' ') {
            lines.push(WorkspaceDiffLine::new("ctx", rest, Some(old_line), Some(new_line)));
            old_line += 1;
            new_line += 1;
        }
    }
    lines
}

pub(super) fn parse_hunk_header(header: &str) -> Option<(u32, u32)> {
    let inner = header.strip_prefix("@@ ")?.split(" @@").next()?;
    let mut parts = inner.split_whitespace();
    let old_part = parts.next()?.strip_prefix('-')?;
    let new_part = parts.next()?.strip_prefix('+')?;
    let old_start = old_part.split(',').next()?.parse::<u32>().ok()?;
    let new_start = new_part.split(',').next()?.parse::<u32>().ok()?;
    Some((old_start, new_start))
}
