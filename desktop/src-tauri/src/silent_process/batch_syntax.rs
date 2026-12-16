use std::path::{Path, PathBuf};

// Sintaxe de linha de batch (.cmd/.bat) que os shims de npm, pnpm e yarn usam.

pub(super) fn extract_invocation_segment(line: &str) -> Option<&str> {
    if !line.contains("%*") {
        return None;
    }
    // Shims do npm usam `endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & "%_prog%" "..." %*`.
    let segment = line.rsplit('&').next().unwrap_or(line).trim();
    let segment = segment.trim_start_matches('@').trim();
    if segment.is_empty() {
        None
    } else {
        Some(segment)
    }
}

pub(super) fn tokenize_batch_line(line: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut has_token = false;

    for ch in line.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    tokens.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            c => {
                current.push(c);
                has_token = true;
            }
        }
    }
    if in_quotes {
        return None;
    }
    if has_token {
        tokens.push(current);
    }
    Some(tokens)
}

pub(super) fn resolve_shim_path(shim_dir: &Path, raw: &str) -> Option<PathBuf> {
    let expanded = expand_dp0_string(shim_dir, raw);
    if expanded.contains('%') {
        return None;
    }
    Some(PathBuf::from(expanded))
}

pub(super) fn expand_dp0_string(shim_dir: &Path, input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    let base = shim_dir.to_string_lossy();
    let base_trimmed = base.trim_end_matches(['\\', '/']);

    while !rest.is_empty() {
        let lower = rest.to_ascii_lowercase();
        if let Some((prefix_len, sep_after)) = match_dp0_prefix(&lower) {
            out.push_str(base_trimmed);
            let after = &rest[prefix_len..];
            if !sep_after && !after.is_empty() && !after.starts_with(['\\', '/']) {
                out.push(std::path::MAIN_SEPARATOR);
            }
            rest = after;
        } else {
            let mut chars = rest.chars();
            if let Some(ch) = chars.next() {
                out.push(ch);
                rest = chars.as_str();
            }
        }
    }
    out
}

fn match_dp0_prefix(lower: &str) -> Option<(usize, bool)> {
    for pat in ["%~dp0\\", "%~dp0/", "%dp0%\\", "%dp0%/"] {
        if lower.starts_with(pat) {
            return Some((pat.len() - 1, true));
        }
    }
    for pat in ["%~dp0", "%dp0%"] {
        if lower.starts_with(pat) {
            return Some((pat.len(), false));
        }
    }
    None
}
