use std::fmt::{self, Display};

use serde::{Deserialize, Serialize};

use crate::agents::CliPreset;

use super::effort::{ReasoningEffortSpec, nearest_supported_effort, normalize_reasoning_effort};
use super::model::{EffortMode, GenericCliSpec, ModelDiscoveryConfig, ModelGroupingMode, ModelTier, ModelTiers, TierEfforts, ProviderAuthDiagnosticRules, ProviderAuthFlowSpec, ProviderAuthProbe, ProviderEnvPreset, ProviderLogoutSpec, ProviderProtocol, ToolTransport};

pub(super) fn default_provider_enabled() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub id: String,
    pub label: String,
    #[serde(default = "default_provider_enabled")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
    pub protocol: ProviderProtocol,
    pub default_command: String,
    pub default_model: String,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub free_models: Vec<String>,
    pub tiers: ModelTiers,
    #[serde(default, skip_serializing_if = "TierEfforts::is_empty")]
    pub tier_efforts: TierEfforts,
    #[serde(default)]
    pub supports_mcp: bool,
    #[serde(default)]
    pub tool_transport: Option<ToolTransport>,
    #[serde(default)]
    pub has_native_web_search: bool,
    #[serde(default)]
    pub supports_sandbox: bool,
    #[serde(default)]
    pub reserved_flags: Vec<String>,
    #[serde(default)]
    pub rate_limit_patterns: Vec<String>,
    #[serde(default)]
    pub model_unavailable_patterns: Vec<String>,
    #[serde(default)]
    pub discovery: Option<ModelDiscoveryConfig>,
    #[serde(default)]
    pub generic: Option<GenericCliSpec>,
    #[serde(default)]
    pub model_grouping: ModelGroupingMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<ReasoningEffortSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_probe: Option<ProviderAuthProbe>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auth_flows: Vec<ProviderAuthFlowSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logout: Option<ProviderLogoutSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env_presets: Vec<ProviderEnvPreset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_diagnostics: Option<ProviderAuthDiagnosticRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_hint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connect_hint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_order: Option<u32>,
    #[serde(default)]
    pub builtin_seed: bool,
}

impl ProviderConfig {
    pub fn effective_tool_transport(&self) -> ToolTransport {
        if self.tool_transport == Some(ToolTransport::None) {
            return ToolTransport::None;
        }
        let protocol_supports_mcp = matches!(
            self.protocol,
            ProviderProtocol::ClaudeLive
                | ProviderProtocol::CodexAppServer
                | ProviderProtocol::CodexJsonl
                | ProviderProtocol::Acp
        );
        if protocol_supports_mcp {
            return ToolTransport::McpNative;
        }
        ToolTransport::VokiaCli
    }

    pub fn has_tools(&self) -> bool {
        !matches!(self.effective_tool_transport(), ToolTransport::None)
    }

    pub fn supported_efforts_for_model(&self, model: &str) -> Vec<String> {
        let Some(spec) = &self.effort else {
            return Vec::new();
        };
        let (base, embedded) = spec.strip_suffix(model);
        let mut levels = spec.supported_levels_for(base);
        if levels.is_empty() && embedded.is_some() {
            // Descoberta de variantes explícitas em `self.models`
            for candidate in &self.models {
                let (cand_base, cand_effort) = spec.strip_suffix(candidate);
                if cand_base == base {
                    if let Some(eff) = cand_effort {
                        if !levels.contains(&eff) {
                            levels.push(eff);
                        }
                    }
                }
            }
        }
        levels
    }

    // Esforço escolhido vale sobre o padrão do nível; sem nível, vale o do nível que usa exatamente este modelo.
    pub fn effort_or_default(&self, chosen: Option<String>, tier: Option<ModelTier>, model: &str) -> Option<String> {
        let explicit = chosen.filter(|effort| !effort.trim().is_empty());
        let default = || match tier {
            Some(tier) => self.tier_efforts.get(tier),
            None => ModelTier::ALL
                .into_iter()
                .filter(|tier| self.tiers.get(*tier).trim() == model.trim())
                .find_map(|tier| self.tier_efforts.get(tier)),
        };
        explicit.or_else(|| default().map(str::to_string))
    }

    pub fn resolve_model_with_effort(&self, model: &str, effort: Option<&str>) -> String {
        let Some(spec) = &self.effort else {
            return model.to_string();
        };
        let Some(normalized) = normalize_reasoning_effort(effort) else {
            return model.to_string();
        };
        if spec.mode != EffortMode::ModelSuffix {
            return model.to_string();
        }
        let (base, existing) = spec.strip_suffix(model);
        let supported = self.supported_efforts_for_model(model);
        let normalized = if supported.is_empty() {
            normalized
        } else {
            match nearest_supported_effort(&normalized, &supported) {
                Some(level) => level,
                None => return model.to_string(),
            }
        };
        if supported.is_empty() && existing.is_none() && !spec.apply_to_all_models {
            return model.to_string();
        }
        let sep = spec.suffix_separator.as_deref().unwrap_or("-");
        let cli_val = spec.map_cli_value(&normalized);
        format!("{base}{sep}{cli_val}")
    }

    pub fn resolve_effort_args(&self, model: &str, effort: Option<&str>) -> Vec<String> {
        let Some(spec) = &self.effort else {
            return Vec::new();
        };
        if spec.mode != EffortMode::Flag || spec.flag_args.is_empty() {
            return Vec::new();
        }
        let Some(normalized) = normalize_reasoning_effort(effort) else {
            return Vec::new();
        };
        let supported = self.supported_efforts_for_model(model);
        let normalized = if supported.is_empty() {
            normalized
        } else {
            match nearest_supported_effort(&normalized, &supported) {
                Some(level) => level,
                None => return Vec::new(),
            }
        };
        if supported.is_empty() && !spec.apply_to_all_models {
            return Vec::new();
        }
        let cli_val = spec.map_cli_value(&normalized);
        spec.flag_args
            .iter()
            .map(|arg| arg.replace("{effort}", cli_val))
            .collect()
    }

    pub fn into_preset(self) -> CliPreset {
        let tool_transport = self.effective_tool_transport();
        CliPreset {
            id: self.id,
            label: self.label,
            enabled: self.enabled,
            disabled_reason: self.disabled_reason,
            models: self.models,
            free_models: self.free_models,
            default_model: self.default_model,
            default_command: self.default_command,
            tiers: self.tiers,
            supports_mcp: self.supports_mcp,
            tool_transport,
            has_native_web_search: self.has_native_web_search,
            supports_sandbox: self.supports_sandbox,
            model_grouping: self.model_grouping,
            effort: self.effort,
            badge_code: self.badge_code,
            display_order: self.display_order,
            builtin_seed: self.builtin_seed,
        }
    }
}

#[derive(Debug)]
pub enum ProviderError {
    LoadFailed(String),
    SaveFailed(String),
    UnknownProvider(String),
}

impl Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProviderError::LoadFailed(message) | ProviderError::SaveFailed(message) => {
                f.write_str(message)
            }
            ProviderError::UnknownProvider(id) => write!(f, "Provedor desconhecido: {id}."),
        }
    }
}
