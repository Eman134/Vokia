use serde::{Deserialize, Serialize};

use crate::provider_auth::{
    ExecutableSource,
    ProviderDiagnosticState,
};
use crate::providers::ProviderConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderConnectionStatus {
    Connected,
    SignedOut,
    Missing,
    Error,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderWithStatus {
    #[serde(flatten)]
    pub config: ProviderConfig,
    pub installed: bool,
    pub connection_status: ProviderConnectionStatus,
    pub diagnostic_state: ProviderDiagnosticState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable_source: Option<ExecutableSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatusSummary {
    pub id: String,
    pub label: String,
    pub installed: bool,
    pub connection_status: ProviderConnectionStatus,
    pub diagnostic_state: ProviderDiagnosticState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable_source: Option<ExecutableSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connect_hint: Option<String>,
    pub supports_free_without_login: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverModelsResult {
    pub models: Vec<String>,
    pub source: String,
    pub warning: Option<String>,
}

const LIVE_SOURCE: &str = "live";
const CACHE_SOURCE: &str = "cache";

impl DiscoverModelsResult {
    pub(super) fn live(models: Vec<String>) -> Self {
        Self { models, source: LIVE_SOURCE.to_string(), warning: None }
    }

    pub(super) fn cached(models: Vec<String>, warning: Option<String>) -> Self {
        Self { models, source: CACHE_SOURCE.to_string(), warning }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectCliResult {
    pub found: bool,
    pub program_path: Option<String>,
    pub help_text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedProviderSetup {
    pub directory: String,
    pub prompt: String,
    pub instructions_file: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSetupResult {
    pub ready: bool,
    pub config: Option<ProviderConfig>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestProviderResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub reply: String,
    pub error_kind: Option<String>,
    pub error_message: Option<String>,
}

impl TestProviderResult {
    pub(super) fn passed(latency_ms: u64, reply: String) -> Self {
        Self { ok: true, latency_ms, reply, error_kind: None, error_message: None }
    }

    pub(super) fn failed(latency_ms: u64, kind: &str, message: String) -> Self {
        Self {
            ok: false,
            latency_ms,
            reply: String::new(),
            error_kind: Some(kind.to_string()),
            error_message: Some(message),
        }
    }
}
