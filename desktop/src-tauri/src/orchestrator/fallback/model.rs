use crate::agents::Agent;
use crate::providers::ModelTier;
use crate::providers::ProviderConfig;
use serde::Deserialize;
use serde::Serialize;

pub(crate) const DEFAULT_COOLDOWN_SECS: u64 = 120;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmTarget {
    pub cli: String,
    #[serde(default, alias = "tier")]
    pub model_tier: Option<ModelTier>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
}

pub(super) fn default_true() -> bool {
    true
}

pub(super) fn default_cooldown_secs() -> u64 {
    DEFAULT_COOLDOWN_SECS
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LlmFallbackSetting {
    Config {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_cooldown_secs", rename = "cooldownSecs")]
        cooldown_secs: u64,
        #[serde(default)]
        chain: Vec<LlmTarget>,
    },
    List(Vec<LlmTarget>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OverrideReason {
    UsageLimit,
    ModelUnavailable,
    ManualTemp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemporaryOverride {
    pub agent: Agent,
    pub cli: String,
    pub model: String,
    #[serde(default)]
    pub model_tier: Option<ModelTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    pub command: String,
    pub original_cli: String,
    pub original_model: String,
    #[serde(default)]
    pub original_tier: Option<ModelTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_reasoning_effort: Option<String>,
    pub reason: OverrideReason,
    pub applied_at: u64,
    #[serde(default)]
    pub expires_at: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct ResolvedCandidate {
    pub cli: String,
    pub model: String,
    pub model_tier: Option<ModelTier>,
    pub reasoning_effort: Option<String>,
    pub command: String,
    pub provider: ProviderConfig,
    pub economy_mode: bool,
}
