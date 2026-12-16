use std::path::{Path, PathBuf};
use std::time::Duration;

use super::super::{home_dir, push_unique_path, DEFAULT_HTTP_TIMEOUT_SECS};

pub const DEFAULT_LOAD_CODE_ASSIST_URL: &str =
    "https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist";
pub const DEFAULT_RETRIEVE_QUOTA_URL: &str =
    "https://daily-cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary";
pub const DEFAULT_ANTIGRAVITY_USER_AGENT: &str = "antigravity/1.104.0";
pub const TOKEN_EXPIRY_MARGIN_MS: u64 = 60_000;

const TOKEN_FILE: &str = "antigravity-oauth-token";
const LEGACY_CREDS_FILE: &str = "oauth_creds.json";

#[derive(Clone, Debug)]
pub struct GeminiReaderConfig {
    pub load_code_assist_url: Option<String>,
    pub retrieve_quota_url: Option<String>,
    pub token_paths: Vec<PathBuf>,
    /// When `None`, reads `GEMINI_API_KEY`. When `Some("")`, treats env as unset.
    pub env_gemini_api_key: Option<String>,
    pub user_agent: String,
    pub timeout: Duration,
}

impl Default for GeminiReaderConfig {
    fn default() -> Self {
        let user_agent = std::env::var("VOKIA_ANTIGRAVITY_USER_AGENT")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_ANTIGRAVITY_USER_AGENT.to_string());
        Self {
            load_code_assist_url: None,
            retrieve_quota_url: None,
            token_paths: default_antigravity_token_paths(),
            env_gemini_api_key: None,
            user_agent,
            timeout: Duration::from_secs(DEFAULT_HTTP_TIMEOUT_SECS),
        }
    }
}

impl GeminiReaderConfig {
    pub(super) fn has_direct_api_key(&self) -> bool {
        match &self.env_gemini_api_key {
            Some(value) => !value.trim().is_empty(),
            None => std::env::var("GEMINI_API_KEY")
                .ok()
                .is_some_and(|value| !value.trim().is_empty()),
        }
    }

    pub(super) fn uses_custom_endpoints(&self) -> bool {
        self.load_code_assist_url.is_some() || self.retrieve_quota_url.is_some()
    }
}

// A pasta do Gemini guarda o token do Antigravity em até três subpastas, mais o formato legado.
fn push_gemini_dir_tokens(paths: &mut Vec<PathBuf>, dir: &Path) {
    push_unique_path(paths, dir.join(TOKEN_FILE));
    push_unique_path(paths, dir.join("antigravity-acp").join(TOKEN_FILE));
    push_unique_path(paths, dir.join("antigravity-cli").join(TOKEN_FILE));
    push_unique_path(paths, dir.join(LEGACY_CREDS_FILE));
}

pub fn default_antigravity_token_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(gemini_dir) = std::env::var_os("GEMINI_DIR").map(PathBuf::from) {
        push_gemini_dir_tokens(&mut paths, &gemini_dir);
    }
    if let Some(home) = home_dir() {
        push_gemini_dir_tokens(&mut paths, &home.join(".gemini"));
        push_unique_path(
            &mut paths,
            home.join(".config").join("antigravity").join(TOKEN_FILE),
        );
    }
    #[cfg(windows)]
    {
        if let Some(app_data) = std::env::var_os("APPDATA").map(PathBuf::from) {
            push_unique_path(
                &mut paths,
                app_data.join("antigravity-cli").join(TOKEN_FILE),
            );
            push_unique_path(&mut paths, app_data.join("antigravity").join(TOKEN_FILE));
        }
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            push_unique_path(
                &mut paths,
                local_app_data.join("antigravity-cli").join(TOKEN_FILE),
            );
        }
    }
    paths
}

/// Classifies direct `GEMINI_API_KEY` (pay-as-you-go) 429 / `limit=0` quota errors.
#[cfg_attr(not(test), allow(dead_code))]
pub fn is_gemini_api_key_quota_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("429")
        || lower.contains("limit: 0")
        || lower.contains("limit=0")
        || lower.contains("resource_exhausted")
        || lower.contains("quota exceeded")
}
