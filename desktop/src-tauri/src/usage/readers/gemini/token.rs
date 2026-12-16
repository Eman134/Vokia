use std::path::PathBuf;

use serde_json::Value as Json;

use super::super::{parse_timestamp_ms, UsageReadError};
use super::config::TOKEN_EXPIRY_MARGIN_MS;

const EXPIRY_FIELDS: [&str; 5] = [
    "expiry_date",
    "expiryDate",
    "expires_at",
    "expiresAt",
    "expiry",
];

// O token pode vir no topo do arquivo ou aninhado em `token`/`credentials`.
fn token_container(parsed: &Json) -> &Json {
    parsed
        .get("token")
        .or_else(|| parsed.get("credentials"))
        .filter(|v| v.is_object())
        .unwrap_or(parsed)
}

fn access_token(container: &Json) -> Option<String> {
    container
        .get("access_token")
        .or_else(|| container.get("accessToken"))
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn expiry_ms(container: &Json) -> Option<u64> {
    EXPIRY_FIELDS
        .iter()
        .find_map(|field| container.get(*field))
        .and_then(parse_timestamp_ms)
}

/// Reads a valid (`expiry > now + 60s`) OAuth `access_token` from the local
/// `antigravity-oauth-token` file without ever storing or refreshing client secrets.
pub fn read_valid_oauth_token(
    paths: &[PathBuf],
    now_ms: u64,
) -> Result<Option<String>, UsageReadError> {
    let mut saw_expired = false;
    let min_expiry_ms = now_ms.saturating_add(TOKEN_EXPIRY_MARGIN_MS);

    for path in paths.iter().filter(|path| path.is_file()) {
        let raw = std::fs::read_to_string(path).map_err(|_| {
            UsageReadError::new("Não foi possível ler o arquivo de token local do Antigravity.")
        })?;
        let parsed: Json = serde_json::from_str(&raw).map_err(|_| {
            UsageReadError::new("Arquivo de token local do Antigravity com JSON inválido.")
        })?;
        let container = token_container(&parsed);
        let Some(token) = access_token(container) else {
            continue;
        };
        match expiry_ms(container) {
            Some(expires_at_ms) if expires_at_ms > min_expiry_ms => return Ok(Some(token)),
            _ => saw_expired = true,
        }
    }

    if saw_expired {
        Err(UsageReadError::new(
            "Token OAuth local do Antigravity expirado; abra uma sessão ativa da CLI para renovar.",
        ))
    } else {
        Ok(None)
    }
}
