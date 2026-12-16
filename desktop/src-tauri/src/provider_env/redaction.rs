use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;

pub(super) const REDACTED_MARKER: &str = "[REDACTED]";

pub(super) const MIN_SECRET_REDACT_LEN: usize = 4;

pub(super) static REGISTERED_SECRETS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

pub(super) fn secrets_registry() -> &'static Mutex<Vec<String>> {
    REGISTERED_SECRETS.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn register_sensitive_secret(secret: &str) {
    let trimmed = secret.trim();
    if trimmed.len() < MIN_SECRET_REDACT_LEN {
        return;
    }
    let mut guard = secrets_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if !guard.iter().any(|existing| existing == trimmed) {
        guard.push(trimmed.to_string());
        // Longer secrets first so substrings don't partially redact a longer token.
        guard.sort_by(|a, b| b.len().cmp(&a.len()));
    }
}

pub fn unregister_sensitive_secret(secret: &str) {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return;
    }
    let mut guard = secrets_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    guard.retain(|existing| existing != trimmed);
}

pub fn redact_registered_secrets(text: &str) -> String {
    let secrets: Vec<String> = {
        let guard = secrets_registry()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        guard.clone()
    };
    let mut out = text.to_string();
    for secret in secrets {
        if out.contains(&secret) {
            out = out.replace(&secret, REDACTED_MARKER);
        }
    }
    out
}
