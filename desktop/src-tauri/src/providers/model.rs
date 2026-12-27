use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::effort::validate_reasoning_effort;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolTransport {
    #[default]
    None,
    McpNative,
    VokiaCli,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelTier {
    Basic,
    #[default]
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

pub(super) const BASIC_MODEL_KEYWORDS: &[&str] = &["flash-lite", "flash", "haiku", "mini", "fast", "low"];
pub(super) const INTERMEDIATE_MODEL_KEYWORDS: &[&str] = &["sonnet", "medium", "pro"];
pub(super) const ADVANCED_MODEL_KEYWORDS: &[&str] = &["opus", "fable", "max", "high", "ultra"];

// Só a palavra inteira conta: "mini" está dentro de "gemini", e "max", dentro de "minimax".
pub(super) fn names_family(model: &str, keyword: &str) -> bool {
    model.match_indices(keyword).any(|(start, found)| {
        let before = model[..start].chars().next_back();
        let after = model[start + found.len()..].chars().next();
        ![before, after].into_iter().flatten().any(char::is_alphabetic)
    })
}

fn tier_by_family(model: &str) -> Option<ModelTier> {
    let name = model.to_ascii_lowercase();
    [
        (ModelTier::Basic, BASIC_MODEL_KEYWORDS),
        (ModelTier::Intermediate, INTERMEDIATE_MODEL_KEYWORDS),
        (ModelTier::Advanced, ADVANCED_MODEL_KEYWORDS),
    ]
    .into_iter()
    .find(|(_, keywords)| keywords.iter().any(|keyword| names_family(&name, keyword)))
    .map(|(tier, _)| tier)
}

impl ModelTier {
    pub const ALL: [ModelTier; 3] = [ModelTier::Basic, ModelTier::Intermediate, ModelTier::Advanced];
}

impl ModelTiers {
    // O apelido ("haiku") não é igual ao id cadastrado, e a lista pode nem ter sido baixada: aí vale a família do nome.
    pub fn tier_of(&self, model: &str) -> Option<ModelTier> {
        let name = model.trim();
        ModelTier::ALL
            .into_iter()
            .find(|tier| self.get(*tier) == name)
            .or_else(|| tier_by_family(name))
    }

    pub fn get(&self, tier: ModelTier) -> &str {
        match tier {
            ModelTier::Basic => &self.basic,
            ModelTier::Intermediate => &self.intermediate,
            ModelTier::Advanced => &self.advanced,
        }
    }
}

// Esforço padrão de cada nível; ausente, a CLI usa o dela.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TierEfforts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intermediate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advanced: Option<String>,
}

impl TierEfforts {
    pub fn is_empty(&self) -> bool {
        *self == TierEfforts::default()
    }

    pub fn get(&self, tier: ModelTier) -> Option<&str> {
        match tier {
            ModelTier::Basic => self.basic.as_deref(),
            ModelTier::Intermediate => self.intermediate.as_deref(),
            ModelTier::Advanced => self.advanced.as_deref(),
        }
    }

    pub fn validated(&self) -> Result<TierEfforts, String> {
        Ok(TierEfforts {
            basic: validate_reasoning_effort(self.basic.as_deref())?,
            intermediate: validate_reasoning_effort(self.intermediate.as_deref())?,
            advanced: validate_reasoning_effort(self.advanced.as_deref())?,
        })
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
