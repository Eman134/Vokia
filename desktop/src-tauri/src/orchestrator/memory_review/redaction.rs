

const REDACTED: &str = "[REDACTED]";
const REDACTED_TOKEN: &str = "[REDACTED_TOKEN]";
const REDACTED_PRIVATE_KEY: &str = "[REDACTED_PRIVATE_KEY]";
const TOKEN_PREFIXES: &[&str] = &[
    "sk-ant-",
    "sk-proj-",
    "sk-",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "github_pat_",
    "xoxb-",
    "xoxp-",
    "AIza",
    "AKIA",
];
const SECRET_KEYS: &[&str] = &[
    "api_key",
    "apikey",
    "auth_token",
    "access_token",
    "secret_key",
    "client_secret",
    "password",
    "passwd",
    "secret",
];
const MIN_TOKEN_BODY_CHARS: usize = 8;
const MIN_BEARER_CHARS: usize = 8;
const MIN_SECRET_VALUE_CHARS: usize = 4;
const BEARER: &str = "bearer ";

// Remove chaves privadas, tokens e credenciais antes de mandar o contexto a um modelo Basic.
pub fn redact_secrets(input: &str) -> String {
    let mut out = input.to_string();
    redact_private_keys(&mut out);
    for prefix in TOKEN_PREFIXES {
        redact_prefixed_tokens(&mut out, prefix);
    }
    let mut joined = out.lines().map(redact_line_kv).collect::<Vec<_>>().join("\n");
    if out.ends_with('\n') && !joined.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

fn redact_private_keys(out: &mut String) {
    while let Some(start) = out.find("-----BEGIN ") {
        let Some(rel_end) = out[start..].find("-----END ") else {
            out.replace_range(start.., REDACTED_PRIVATE_KEY);
            break;
        };
        let end_line_start = start + rel_end;
        let end_pos = out[end_line_start..].find('\n').map_or(out.len(), |offset| end_line_start + offset);
        out.replace_range(start..end_pos, REDACTED_PRIVATE_KEY);
    }
}

fn redact_prefixed_tokens(out: &mut String, prefix: &str) {
    let mut cursor = 0;
    while let Some(rel) = out[cursor..].find(prefix) {
        let start = cursor + rel;
        let rest = &out[start..];
        let token_len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')))
            .unwrap_or(rest.len());
        if token_len >= prefix.len() + MIN_TOKEN_BODY_CHARS {
            out.replace_range(start..start + token_len, REDACTED_TOKEN);
            cursor = start + REDACTED_TOKEN.len();
        } else {
            cursor = start + prefix.len();
        }
    }
}

fn value_len(rest: &str) -> usize {
    rest.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';'))
        .unwrap_or(rest.len())
}

pub(super) fn redact_line_kv(line: &str) -> String {
    let mut result = line.to_string();
    redact_bearer(&mut result);
    for key in SECRET_KEYS {
        redact_key_value(&mut result, key);
    }
    result
}

fn redact_bearer(result: &mut String) {
    let Some(pos) = result.to_ascii_lowercase().find(BEARER) else {
        return;
    };
    let val_start = pos + BEARER.len();
    let val_len = value_len(&result[val_start..]);
    if val_len >= MIN_BEARER_CHARS {
        result.replace_range(val_start..val_start + val_len, REDACTED);
    }
}

// Só a primeira ocorrência da chave na linha, seguida de `=` ou `:`, tem o valor trocado.
fn redact_key_value(result: &mut String, key: &str) {
    let Some(idx) = result.to_ascii_lowercase().find(key) else {
        return;
    };
    let after_key = idx + key.len();
    let tail = &result[after_key..];
    let trimmed_start = tail.trim_start_matches([' ', '"', '\'']);
    if !trimmed_start.starts_with(['=', ':']) {
        return;
    }
    let sep_offset = tail.len() - trimmed_start.len();
    let after_sep = &trimmed_start[1..];
    let ws = after_sep.len() - after_sep.trim_start_matches([' ', '"', '\'']).len();
    let val_start = after_key + sep_offset + 1 + ws;
    if val_start >= result.len() {
        return;
    }
    let val_rest = &result[val_start..];
    let val_len = value_len(val_rest);
    if val_len >= MIN_SECRET_VALUE_CHARS && !val_rest.starts_with("[REDACTED") {
        result.replace_range(val_start..val_start + val_len, REDACTED);
    }
}

pub(super) fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    text.chars().take(max_chars).collect()
}

pub(super) fn truncate_tail_chars(text: &str, max_chars: usize) -> String {
    let total = text.chars().count();
    if total <= max_chars {
        return text.to_string();
    }
    text.chars().skip(total - max_chars).collect()
}
