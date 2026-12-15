use super::super::step_labels::redact_secrets;

const REDACTED: &str = "[oculto]";
const PEM_BEGIN: &str = "-----BEGIN ";
const PEM_PRIVATE_KEY_HEADER: &str = "PRIVATE KEY-----";
const PEM_END: &str = "-----END ";
const PEM_DASHES: &str = "-----";

const COMPACT_SECRET_KEYS: [&str; 13] = [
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

pub fn redact_work_step_text(text: &str) -> String {
    let without_pem = redact_pem_blocks(text);
    let base = redact_secrets(&without_pem);
    redact_compact_key_values(&base)
}

fn redact_pem_blocks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(PEM_BEGIN) {
        let after_begin = &rest[start..];
        let Some(header_end) = after_begin.find(PEM_PRIVATE_KEY_HEADER) else {
            let skip = start + PEM_BEGIN.len();
            out.push_str(&rest[..skip]);
            rest = &rest[skip..];
            continue;
        };
        out.push_str(&rest[..start]);
        out.push_str(REDACTED);
        let body = &after_begin[header_end + PEM_PRIVATE_KEY_HEADER.len()..];
        match after_pem_end_line(body) {
            Some(after) => rest = after,
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

// Avança até o final da linha `-----END ... PRIVATE KEY-----`.
fn after_pem_end_line(body: &str) -> Option<&str> {
    let end_tail = &body[body.find(PEM_END)?..];
    let after_prefix = &end_tail[end_tail.find(PEM_DASHES)? + PEM_DASHES.len()..];
    let final_dashes = after_prefix.find(PEM_DASHES)?;
    Some(&after_prefix[final_dashes + PEM_DASHES.len()..])
}

// Mascara padrões compactos sem espaço após `:` como `"api_key":"secret"` ou `token:abc123`.
fn redact_compact_key_values(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end();
        let tail = &piece[word.len()..];
        if let Some(masked) = mask_compact_colon_pair(word) {
            out.push_str(&masked);
            out.push_str(tail);
        } else {
            out.push_str(piece);
        }
    }
    out
}

fn mask_compact_colon_pair(word: &str) -> Option<String> {
    // Evita quebrar URLs (`https://...`) e caminhos Windows (`C:\...`).
    if word.contains("://") {
        return None;
    }
    let colon = word.find(':')?;
    let key_part = &word[..colon];
    let val_part = &word[colon + 1..];
    if val_part.is_empty() || val_part.contains(REDACTED) {
        return None;
    }
    let clean_key = key_part
        .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
        .to_ascii_uppercase();
    if !COMPACT_SECRET_KEYS.iter().any(|hint| clean_key.contains(hint)) {
        return None;
    }
    let trimmed_val = val_part.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | '}' | ']' | ';'));
    if trimmed_val.is_empty() {
        return None;
    }
    let idx = val_part.find(trimmed_val)?;
    Some(format!(
        "{key_part}:{}{REDACTED}{}",
        &val_part[..idx],
        &val_part[idx + trimmed_val.len()..]
    ))
}
