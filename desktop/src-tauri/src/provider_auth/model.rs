use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::providers::AuthFlowKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderDiagnosticState {
    NotInstalled,
    InstalledSignedOut,
    Connected,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExecutableSource {
    Path,
    KnownDir,
    Explicit,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ResolvedExecutable {
    pub program: PathBuf,
    pub base_args: Vec<String>,
    pub source: ExecutableSource,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticClassification {
    pub category: String, // "unauthorized_401" | "forbidden_403" | "incompatible" | "other"
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDiagnosticResult {
    pub installed: bool,
    pub state: ProviderDiagnosticState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable_source: Option<ExecutableSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_category: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LoginSessionPhase {
    Starting,
    AwaitingBrowser,
    AwaitingDeviceCode,
    AwaitingPasteCode,
    Completed,
    Cancelled,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderLoginState {
    pub provider_id: String,
    pub flow_id: String,
    pub kind: AuthFlowKind,
    pub phase: LoginSessionPhase,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_category: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderLogoutResult {
    pub ok: bool,
    pub provider_id: String,
    pub shares_terminal_login: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    pub message: String,
}

impl ProviderDiagnosticResult {
    pub(super) fn not_installed(detail: String) -> Self {
        Self {
            installed: false,
            state: ProviderDiagnosticState::NotInstalled,
            version: None,
            executable_path: None,
            executable_source: None,
            detail: Some(detail),
            error_category: None,
        }
    }

    pub(super) fn installed(
        state: ProviderDiagnosticState,
        executable: &ResolvedExecutable,
        version: Option<String>,
        detail: Option<String>,
    ) -> Self {
        Self {
            installed: true,
            state,
            version,
            executable_path: Some(executable.program.display().to_string()),
            executable_source: Some(executable.source),
            detail,
            error_category: None,
        }
    }

    pub(super) fn probe_failed(
        executable: &ResolvedExecutable,
        category: String,
        detail: String,
    ) -> Self {
        let mut result = Self::installed(
            ProviderDiagnosticState::Error,
            executable,
            None,
            Some(detail),
        );
        result.error_category = Some(category);
        result
    }
}

impl ProviderLoginState {
    pub(super) fn new(
        provider_id: &str,
        flow_id: &str,
        kind: AuthFlowKind,
        phase: LoginSessionPhase,
        message: String,
    ) -> Self {
        Self {
            provider_id: provider_id.to_string(),
            flow_id: flow_id.to_string(),
            kind,
            phase,
            url: None,
            user_code: None,
            message: Some(message),
            error_category: None,
        }
    }
}
