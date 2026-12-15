use std::env;

use super::secrets::redact_secrets;

pub const MAX_ARG_CHARS: usize = 48;

pub(super) const ELLIPSIS: char = '…';

pub(super) fn sanitize_list_path(path: &str, home: Option<&str>) -> String {
    let safe = redact_secrets(path);
    let shortened = shorten_home(safe.trim(), home);
    truncate_arg(&shortened)
}

pub(super) fn sanitize_arg(arg: &str) -> String {
    let safe = redact_secrets(arg);
    truncate_arg(&safe)
}

pub fn truncate_arg(text: &str) -> String {
    let normalized: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.chars().count() <= MAX_ARG_CHARS {
        return normalized;
    }
    let mut out: String = normalized.chars().take(MAX_ARG_CHARS - 1).collect();
    out.push(ELLIPSIS);
    out
}

pub fn shorten_home(path: &str, home: Option<&str>) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let Some(home_dir) = home.map(str::trim).filter(|h| !h.is_empty()) else {
        return trimmed.to_string();
    };
    let home_norm = home_dir.trim_end_matches(['/', '\\']);
    if home_norm.is_empty() {
        return trimmed.to_string();
    }
    let path_slash = trimmed.replace('\\', "/");
    let home_slash = home_norm.replace('\\', "/");
    let is_windows = home_slash.as_bytes().get(1) == Some(&b':');
    let matches = if is_windows {
        path_slash.len() >= home_slash.len()
            && path_slash[..home_slash.len()].eq_ignore_ascii_case(&home_slash)
    } else {
        path_slash.starts_with(&home_slash)
    };
    if !matches {
        return trimmed.to_string();
    }
    let rest = &path_slash[home_slash.len()..];
    if rest.is_empty() || rest == "/" {
        "~".to_string()
    } else if let Some(tail) = rest.strip_prefix('/') {
        if tail.is_empty() {
            "~".to_string()
        } else {
            format!("~/{tail}")
        }
    } else {
        trimmed.to_string()
    }
}

pub(super) fn current_home() -> Option<String> {
    env::var("HOME")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| env::var("USERPROFILE").ok().filter(|v| !v.trim().is_empty()))
}

pub(super) fn file_basename(path: &str) -> String {
    let trimmed = path.trim().trim_end_matches(['/', '\\']);
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return String::new();
    }
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .to_string()
}
