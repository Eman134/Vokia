use super::model::ToolChange;
use crate::commands::workspace_tree::parse_unified_diff;
use serde_json::Value;
use std::fmt::Write;

pub(super) const PATCH_REMOVED: char = '-';

pub(super) const PATCH_ADDED: char = '+';

pub(super) const MAX_PATCH_HUNK_LINES: usize = 400;

pub(super) const MAX_PATCH_HUNKS: usize = 40;

pub(super) const MAX_LCS_CELLS: usize = 200_000;

pub(super) const MAX_DIFF_CHARS: usize = 96_000;

pub(super) const MAX_DIFF_LINES: usize = 2000;

pub(super) const CHANGE_PREVIEW_MAX_CHARS: usize = 400;

// A atividade vai inteira em cada evento e no banco: o hover mostra só o começo do diff.
pub(super) const CHANGE_PREVIEW_MAX_LINES: usize = 40;

pub(super) const CHANGE_LINE_MAX_CHARS: usize = 200;

// Contagem na chegada do tool_use; o structuredPatch, quando vem no resultado, a substitui no Edit.
pub(super) fn written_lines(name: &str, input: &Value) -> (Option<u32>, Option<u32>) {
    match name.to_ascii_lowercase().as_str() {
        "write" => match input["content"].as_str() {
            Some(content) => (Some(split_lines(content).len() as u32), Some(0)),
            None => (None, None),
        },
        "edit" => edit_counts(input).map_or((None, None), |(a, r)| (Some(a), Some(r))),
        "multiedit" => {
            let Some(edits) = input["edits"].as_array() else {
                return (None, None);
            };
            let (added, removed) = edits
                .iter()
                .filter_map(edit_counts)
                .fold((0, 0), |(a, r), (added, removed)| (a + added, r + removed));
            (Some(added), Some(removed))
        }
        _ => (None, None),
    }
}

// Trecho que o usuário vê no hover: o início do que foi gravado, e o trecho trocado quando o Edit traz old_string.
pub(super) fn change_of(name: &str, input: &Value) -> Option<ToolChange> {
    match name.to_ascii_lowercase().as_str() {
        "write" => input["content"].as_str().map(|content| ToolChange {
            added: preview_of(content),
            removed: None,
            lines: Vec::new(),
            hidden_lines: 0,
        }),
        "edit" => {
            let added = input["new_string"].as_str()?;
            Some(ToolChange {
                added: preview_of(added),
                removed: input["old_string"].as_str().map(preview_of),
                lines: Vec::new(),
                hidden_lines: 0,
            })
        }
        _ => None,
    }
}

// O structuredPatch vira diff unificado para sair numerado pelo mesmo parser do Diff & review.
pub(super) fn patch_change(patch: &Value) -> Option<ToolChange> {
    let mut unified = String::new();
    for hunk in patch.as_array()?.iter().take(MAX_PATCH_HUNKS) {
        let Some(lines) = hunk["lines"].as_array() else {
            continue;
        };
        let field = |key: &str| hunk[key].as_u64().unwrap_or(1);
        let _ = writeln!(
            unified,
            "@@ -{},{} +{},{} @@",
            field("oldStart"),
            field("oldLines"),
            field("newStart"),
            field("newLines")
        );
        for line in lines.iter().take(MAX_PATCH_HUNK_LINES).filter_map(Value::as_str) {
            // O primeiro caractere é o sinal da linha, fora do teto.
            unified.extend(line.chars().take(CHANGE_LINE_MAX_CHARS + 1));
            unified.push('\n');
        }
    }
    let mut lines = parse_unified_diff(&unified);
    if lines.is_empty() {
        return None;
    }
    let hidden_lines = lines.len().saturating_sub(CHANGE_PREVIEW_MAX_LINES) as u32;
    lines.truncate(CHANGE_PREVIEW_MAX_LINES);
    Some(ToolChange { added: String::new(), removed: None, lines, hidden_lines })
}

pub(super) fn preview_of(text: &str) -> String {
    text.chars().take(CHANGE_PREVIEW_MAX_CHARS).collect()
}

pub(super) fn edit_counts(input: &Value) -> Option<(u32, u32)> {
    let old = input["old_string"].as_str()?;
    let new = input["new_string"].as_str()?;
    Some(diff_counts(old, new))
}

pub(super) fn patch_counts(patch: &Value) -> Option<(u32, u32)> {
    let hunks = patch.as_array()?;
    let mut added = 0;
    let mut removed = 0;
    for hunk in hunks.iter().take(MAX_PATCH_HUNKS) {
        let Some(lines) = hunk["lines"].as_array() else {
            continue;
        };
        for line in lines.iter().take(MAX_PATCH_HUNK_LINES) {
            match line.as_str().and_then(|text| text.chars().next()) {
                Some(PATCH_ADDED) => added += 1,
                Some(PATCH_REMOVED) => removed += 1,
                _ => {}
            }
        }
    }
    Some((added, removed))
}

pub(super) fn split_lines(text: &str) -> Vec<&str> {
    let end = text
        .char_indices()
        .nth(MAX_DIFF_CHARS)
        .map_or(text.len(), |(index, _)| index);
    let mut lines: Vec<&str> = text[..end]
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines.truncate(MAX_DIFF_LINES);
    lines
}

// Mesma conta do Orca: linhas fora da subsequência comum mais longa; acima do teto de células, só prefixo e sufixo.
pub(super) fn diff_counts(old: &str, new: &str) -> (u32, u32) {
    let old_lines = split_lines(old);
    let new_lines = split_lines(new);
    let prefix = old_lines
        .iter()
        .zip(&new_lines)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = old_lines[prefix..]
        .iter()
        .rev()
        .zip(new_lines[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let old_mid = &old_lines[prefix..old_lines.len() - suffix];
    let new_mid = &new_lines[prefix..new_lines.len() - suffix];
    if old_mid.len() * new_mid.len() > MAX_LCS_CELLS {
        return (new_mid.len() as u32, old_mid.len() as u32);
    }
    let common = lcs_length(old_mid, new_mid);
    (
        (new_mid.len() - common) as u32,
        (old_mid.len() - common) as u32,
    )
}

pub(super) fn lcs_length(old: &[&str], new: &[&str]) -> usize {
    let mut previous = vec![0usize; new.len() + 1];
    let mut current = vec![0usize; new.len() + 1];
    for old_line in old {
        for (column, new_line) in new.iter().enumerate() {
            current[column + 1] = if old_line == new_line {
                previous[column] + 1
            } else {
                current[column].max(previous[column + 1])
            };
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[new.len()]
}
