
pub(super) const REDACTED: &str = "[oculto]";

pub(super) const SECRET_PREFIXES: [&str; 17] = [
    "sk-ant-",
    "sk-proj-",
    "sk-",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "AKIA",
    "AIza",
    "glpat-",
    "npm_",
    "pypi-",
];

pub(super) const SECRET_NAME_HINTS: [&str; 13] = [
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "API_KEY",
    "APIKEY",
    "PRIVATE_KEY",
    "CREDENTIAL",
    "AUTHORIZATION",
    "ACCESS_KEY",
    "AUTH_KEY",
    "SIGNING_KEY",
    "CLIENT_SECRET",
];

pub(super) const SECRET_FLAGS: [&str; 17] = [
    "--token",
    "--access-token",
    "--password",
    "--passwd",
    "--secret",
    "--api-key",
    "--apikey",
    "--auth",
    "--bearer",
    "--oauth2-bearer",
    "--user",
    "-u",
    "--proxy-user",
    "-U",
    "--client-secret",
    "--private-key",
    "--key",
];

pub(super) const URL_SECRET_PARAMS: [&str; 9] = [
    "api_key",
    "apikey",
    "api-key",
    "token",
    "access_token",
    "auth",
    "secret",
    "password",
    "passwd",
];

pub fn redact_secrets(text: &str) -> String {
    let step0 = crate::provider_env::redact_registered_secrets(text);
    let step1 = redact_url_credentials(&step0);
    let step2 = redact_url_query_secrets(&step1);
    redact_tokens_and_assignments(&step2)
}

pub(super) fn redact_url_credentials(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(scheme_pos) = rest.find("://") {
        let after_scheme = scheme_pos + 3;
        out.push_str(&rest[..after_scheme]);
        let tail = &rest[after_scheme..];
        let auth_end = tail
            .find(['/', '?', '#', ' ', '\t', '\r', '\n', '"', '\''])
            .unwrap_or(tail.len());
        let authority = &tail[..auth_end];
        if let Some(at_pos) = authority.rfind('@') {
            out.push_str(&authority[at_pos + 1..]);
            rest = &tail[auth_end..];
        } else {
            out.push_str(authority);
            rest = &tail[auth_end..];
        }
    }
    out.push_str(rest);
    out
}

pub(super) fn redact_url_query_secrets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let Some(ch) = text[i..].chars().next() else {
            break;
        };
        out.push(ch);
        i += ch.len_utf8();
        if ch == '?' || ch == '&' {
            let rest = &text[i..];
            let seg_end = rest
                .find(['&', ' ', '\t', '\r', '\n', '"', '\'', '#'])
                .unwrap_or(rest.len());
            let segment = &rest[..seg_end];
            if let Some((key, val)) = segment.split_once('=') {
                let key_lower = key.to_ascii_lowercase();
                if !val.is_empty() && URL_SECRET_PARAMS.iter().any(|p| key_lower == *p) {
                    out.push_str(key);
                    out.push('=');
                    out.push_str(REDACTED);
                    i += seg_end;
                }
            }
        }
    }
    out
}

pub(super) fn redact_tokens_and_assignments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut hide_next = false;
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end();
        let tail = &piece[word.len()..];
        if word.is_empty() {
            out.push_str(piece);
            continue;
        }
        let core = word.trim_matches(['"', '\'', '`', ',', ';']);
        let lower = core.to_ascii_lowercase();
        if hide_next {
            if lower == "bearer" || lower == "basic" || lower == "token" {
                out.push_str(piece);
            } else {
                out.push_str(&replace_core(word, core, REDACTED));
                out.push_str(tail);
                hide_next = false;
            }
            continue;
        }
        if lower == "bearer" {
            out.push_str(piece);
            hide_next = true;
            continue;
        }
        if is_secret_flag(core) {
            out.push_str(piece);
            hide_next = true;
            continue;
        }
        if let Some(masked) = secret_flag_assignment_masked(word, core) {
            out.push_str(&masked);
            out.push_str(tail);
            continue;
        }
        if let Some(masked) = env_assignment_masked(word, core) {
            out.push_str(&masked);
            out.push_str(tail);
            continue;
        }
        if is_secret_header_label(core) {
            out.push_str(piece);
            hide_next = true;
            continue;
        }
        if let Some(masked) = prefixed_secret_masked(word, core) {
            out.push_str(&masked);
            out.push_str(tail);
            continue;
        }
        out.push_str(piece);
    }
    out
}

pub(super) fn replace_core(word: &str, core: &str, replacement: &str) -> String {
    if core.is_empty() {
        return word.to_string();
    }
    word.replacen(core, replacement, 1)
}

pub(super) fn is_secret_flag(core: &str) -> bool {
    let lower = core.to_ascii_lowercase();
    SECRET_FLAGS.iter().any(|flag| lower == *flag)
}

pub(super) fn secret_flag_assignment_masked(word: &str, core: &str) -> Option<String> {
    let (flag, val) = core.split_once('=')?;
    if val.is_empty() || !is_secret_flag(flag) {
        return None;
    }
    let idx = word.rfind(val)?;
    Some(format!("{}{REDACTED}{}", &word[..idx], &word[idx + val.len()..]))
}

pub(super) fn env_assignment_masked(word: &str, core: &str) -> Option<String> {
    let (raw_name, value) = core.split_once('=')?;
    let name = raw_name.trim_start_matches("$env:").trim_start_matches('$');
    if value.is_empty() || !is_sensitive_name(name) {
        return None;
    }
    let idx = word.rfind(value)?;
    Some(format!("{}{REDACTED}{}", &word[..idx], &word[idx + value.len()..]))
}

pub(super) fn is_secret_header_label(core: &str) -> bool {
    let Some(prefix) = core.strip_suffix(':') else {
        return false;
    };
    is_sensitive_name(prefix.trim_matches(['"', '\'', '`']))
}

pub(super) fn prefixed_secret_masked(word: &str, core: &str) -> Option<String> {
    let has_prefix = SECRET_PREFIXES.iter().any(|p| core.starts_with(*p));
    let is_jwt = core.starts_with("eyJ") && core.matches('.').count() == 2 && core.len() >= 20;
    if (has_prefix && core.chars().count() >= 8) || is_jwt {
        Some(replace_core(word, core, REDACTED))
    } else {
        None
    }
}

pub(super) fn is_sensitive_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    SECRET_NAME_HINTS.iter().any(|hint| upper.contains(*hint))
}
