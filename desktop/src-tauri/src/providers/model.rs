use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolTransport {
    #[default]
    None,
    McpNative,
    VokiaCli,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelTier {
    Basic,
    Intermediate,
    Advanced,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelTiers {
    pub basic: String,
    pub intermediate: String,
    pub advanced: String,
}

impl ModelTiers {
    pub fn tier_of(&self, model: &str) -> Option<ModelTier> {
        [ModelTier::Basic, ModelTier::Intermediate, ModelTier::Advanced]
            .into_iter()
            .find(|tier| self.get(*tier) == model.trim())
    }

    pub fn get(&self, tier: ModelTier) -> &str {
        match tier {
            ModelTier::Basic => &self.basic,
            ModelTier::Intermediate => &self.intermediate,
            ModelTier::Advanced => &self.advanced,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderProtocol {
    ClaudeLive,
    CodexAppServer,
    CodexJsonl,
    Acp,
    OpenCodeJson,
    AntigravityStream,
    GenericCli,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDiscoveryConfig {
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub json_path: Option<String>,
    #[serde(default)]
    pub cache_file: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenericCliSpec {
    #[serde(default)]
    pub prompt_args: Vec<String>,
    #[serde(default)]
    pub prompt_via_stdin: bool,
    #[serde(default)]
    pub model_flag: Option<String>,
    #[serde(default)]
    pub dir_flag: Option<String>,
    #[serde(default)]
    pub json_output_args: Vec<String>,
    #[serde(default)]
    pub text_json_paths: Vec<String>,
    #[serde(default)]
    pub error_json_paths: Vec<String>,
    #[serde(default)]
    pub model_json_path: Option<String>,
    #[serde(default)]
    pub input_tokens_json_path: Option<String>,
    #[serde(default)]
    pub output_tokens_json_path: Option<String>,
    #[serde(default)]
    pub cost_usd_json_path: Option<String>,
    #[serde(default)]
    pub sandbox_args: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EffortMode {
    #[default]
    None,
    Flag,
    ModelSuffix,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModelGroupingMode {
    #[default]
    Flat,
    ByPrefixFreeFirst,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelEffortRule {
    pub pattern: String,
    #[serde(default)]
    pub levels: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthProbe {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env_vars: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub credential_files: Vec<String>,
    #[serde(default)]
    pub free_without_login: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuthFlowKind {
    Browser,
    DeviceCode,
    PasteCode,
    ApiKey,
    FreeNoLogin,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthFlowSpec {
    pub id: String,
    pub kind: AuthFlowKind,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command_args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_var: Option<String>,
    #[serde(default)]
    pub sensitive: bool,
    #[serde(default)]
    pub supports_app_server_rpc: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderLogoutSpec {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command_args: Vec<String>,
    #[serde(default)]
    pub shares_terminal_login: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clear_env_vars: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderEnvPreset {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    #[serde(default)]
    pub sensitive: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthDiagnosticRules {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub version_args: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unauthorized_401_patterns: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbidden_403_patterns: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub incompatible_patterns: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unauthorized_401_hint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forbidden_403_hint: Option<String>,
}
