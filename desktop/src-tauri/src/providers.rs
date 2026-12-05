use std::collections::BTreeMap;
use std::fmt::{self, Display};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::agents::{write_atomic, CliPreset};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolTransport {
    #[default]
    None,
    McpNative,
    VokiaCli,
}

const PROVIDERS_FILE: &str = "providers.json";
const PROVIDERS_FILE_TMP: &str = "providers.json.tmp";
const FILE_VERSION: u32 = 1;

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
pub struct ReasoningEffortSpec {
    #[serde(default)]
    pub levels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_level: Option<String>,
    #[serde(default)]
    pub mode: EffortMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suffix_separator: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flag_args: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub value_map: BTreeMap<String, String>,
    #[serde(default)]
    pub apply_to_all_models: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_rules: Vec<ModelEffortRule>,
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

// Escala própria do Vokia, igual para todos os provedores; cada provedor declara quais níveis aceita e o resto cai no mais próximo.
pub const EFFORT_LADDER: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const EFFORT_MAX_CHARS: usize = 32;

pub fn normalize_reasoning_effort(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.as_str() {
        "maximum" => Some("max".to_string()),
        _ => Some(trimmed),
    }
}

pub fn effort_rank(effort: &str) -> Option<usize> {
    EFFORT_LADDER.iter().position(|known| *known == effort)
}

// Nível pedido que o provedor não aceita vira o aceito mais próximo da escala (empate vai para o menor: custo e segurança).
pub fn nearest_supported_effort(requested: &str, supported: &[String]) -> Option<String> {
    if supported.iter().any(|level| level == requested) {
        return Some(requested.to_string());
    }
    let wanted = effort_rank(requested)?;
    supported
        .iter()
        .filter_map(|level| effort_rank(level).map(|rank| (rank, level)))
        .min_by_key(|(rank, _)| (rank.abs_diff(wanted), *rank))
        .map(|(_, level)| level.clone())
}

pub fn validate_reasoning_effort(raw: Option<&str>) -> Result<Option<String>, String> {
    let Some(normalized) = normalize_reasoning_effort(raw) else {
        return Ok(None);
    };
    if normalized.chars().count() > EFFORT_MAX_CHARS
        || !normalized
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_')
    {
        return Err(format!("Nível de esforço de raciocínio inválido: {normalized}."));
    }
    Ok(Some(normalized))
}

impl ReasoningEffortSpec {
    pub fn supported_levels_for(&self, model: &str) -> Vec<String> {
        let lower = model.trim().to_ascii_lowercase();
        for rule in &self.model_rules {
            let pat = rule.pattern.trim().to_ascii_lowercase();
            if !pat.is_empty() && lower.contains(&pat) {
                return rule.levels.clone();
            }
        }
        if self.apply_to_all_models {
            self.levels.clone()
        } else {
            Vec::new()
        }
    }

    pub fn strip_suffix<'a>(&self, model: &'a str) -> (&'a str, Option<String>) {
        let sep = self.suffix_separator.as_deref().unwrap_or("-");
        if let Some((base, suffix)) = model.rsplit_once(sep) {
            let normalized = normalize_reasoning_effort(Some(suffix));
            if let Some(level) = normalized {
                let known = self.levels.iter().any(|l| l == &level)
                    || effort_rank(&level).is_some()
                    || self.value_map.values().any(|v| v.eq_ignore_ascii_case(suffix));
                if known && !base.is_empty() {
                    return (base, Some(level));
                }
            }
        }
        (model, None)
    }

    pub fn map_cli_value<'a>(&'a self, effort: &'a str) -> &'a str {
        self.value_map
            .get(effort)
            .map(String::as_str)
            .unwrap_or(effort)
    }
}

fn default_provider_enabled() -> bool {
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

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProvidersFile {
    version: u32,
    providers: Vec<ProviderConfig>,
}

pub struct ProviderRegistry {
    file: Option<PathBuf>,
    state: Mutex<Result<Vec<ProviderConfig>, String>>,
}

impl ProviderRegistry {
    pub fn load(dir: &Path) -> ProviderRegistry {
        let file = dir.join(PROVIDERS_FILE);
        let state = read_or_seed(dir, &file).map_err(|error| error.to_string());
        ProviderRegistry {
            file: Some(file),
            state: Mutex::new(state),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))] // usado só nos testes
    pub fn seeded() -> ProviderRegistry {
        ProviderRegistry {
            file: None,
            state: Mutex::new(Ok(initial_providers())),
        }
    }

    pub fn list(&self) -> Result<Vec<ProviderConfig>, ProviderError> {
        match &*self.lock() {
            Ok(providers) => Ok(providers.clone()),
            Err(message) => Err(ProviderError::LoadFailed(message.clone())),
        }
    }

    pub fn get(&self, id: &str) -> Result<ProviderConfig, ProviderError> {
        let list = self.list()?;
        if let Some(found) = list.iter().find(|provider| provider.id == id) {
            return Ok(found.clone());
        }
        if id == "gemini" {
            if let Some(alias) = list.into_iter().find(|provider| provider.id == "antigravity") {
                return Ok(alias);
            }
        }
        Err(ProviderError::UnknownProvider(id.to_string()))
    }

    pub fn presets(&self) -> Result<Vec<CliPreset>, ProviderError> {
        Ok(self
            .list()?
            .into_iter()
            .map(ProviderConfig::into_preset)
            .collect())
    }

    pub fn save_provider(&self, config: ProviderConfig) -> Result<ProviderConfig, ProviderError> {
        let mut state = self.lock();
        let providers = match &mut *state {
            Ok(providers) => providers,
            Err(message) => return Err(ProviderError::LoadFailed(message.clone())),
        };
        let mut next = providers.clone();
        if let Some(existing) = next.iter_mut().find(|item| item.id == config.id) {
            *existing = config.clone();
        } else {
            next.push(config.clone());
        }
        if let Some(file) = &self.file {
            write_file(file, &next).map_err(ProviderError::SaveFailed)?;
        }
        *providers = next;
        Ok(config)
    }

    pub fn remove_provider(&self, id: &str) -> Result<(), ProviderError> {
        let mut state = self.lock();
        let providers = match &mut *state {
            Ok(providers) => providers,
            Err(message) => return Err(ProviderError::LoadFailed(message.clone())),
        };
        let index = providers
            .iter()
            .position(|item| item.id == id)
            .ok_or_else(|| ProviderError::UnknownProvider(id.to_string()))?;
        let mut next = providers.clone();
        next.remove(index);
        if let Some(file) = &self.file {
            write_file(file, &next).map_err(ProviderError::SaveFailed)?;
        }
        *providers = next;
        Ok(())
    }

    pub fn set_enabled(
        &self,
        id: &str,
        enabled: bool,
        reason: Option<&str>,
    ) -> Result<ProviderConfig, ProviderError> {
        let mut state = self.lock();
        let providers = match &mut *state {
            Ok(providers) => providers,
            Err(message) => return Err(ProviderError::LoadFailed(message.clone())),
        };
        let mut next = providers.clone();
        let target = next
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or_else(|| ProviderError::UnknownProvider(id.to_string()))?;
        target.enabled = enabled;
        target.disabled_reason = if enabled {
            None
        } else {
            reason
                .map(str::trim)
                .filter(|r| !r.is_empty())
                .map(ToString::to_string)
        };
        let updated = target.clone();
        if let Some(file) = &self.file {
            write_file(file, &next).map_err(ProviderError::SaveFailed)?;
        }
        *providers = next;
        Ok(updated)
    }

    pub fn update_cached_models(&self, id: &str, models: Vec<String>) -> Result<(), ProviderError> {
        let mut state = self.lock();
        let providers = match &mut *state {
            Ok(providers) => providers,
            Err(message) => return Err(ProviderError::LoadFailed(message.clone())),
        };
        let mut next = providers.clone();
        let target = next
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or_else(|| ProviderError::UnknownProvider(id.to_string()))?;
        target.models = models;
        if let Some(file) = &self.file {
            write_file(file, &next).map_err(ProviderError::SaveFailed)?;
        }
        *providers = next;
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, Result<Vec<ProviderConfig>, String>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) fn initial_presets() -> Vec<CliPreset> {
    initial_providers()
        .into_iter()
        .map(ProviderConfig::into_preset)
        .collect()
}

fn default_rate_limit_patterns() -> Vec<String> {
    vec_str(&[
        "usage_limit_reached",
        "hit your limit",
        "out of extra usage",
        "rate_limit_error",
        "limite esgotado",
        "429",
        "quota",
        "resource_exhausted",
        "rate limit",
        "too many requests",
    ])
}

pub(crate) fn initial_providers() -> Vec<ProviderConfig> {
    let default_rate_limits = default_rate_limit_patterns();
    let default_model_unavailable = vec_str(&[
        "model_not_found",
        "does not have access to",
        "not available for your account",
        "model is not supported",
    ]);

    let mut codex_effort_map = BTreeMap::new();
    codex_effort_map.insert("max".to_string(), "xhigh".to_string());

    vec![
        ProviderConfig {
            id: "claude".to_string(),
            label: "Claude Code".to_string(),
            enabled: true,
            disabled_reason: None,
            protocol: ProviderProtocol::ClaudeLive,
            default_command: "claude".to_string(),
            default_model: "haiku".to_string(),
            models: vec_str(&["haiku", "sonnet", "opus"]),
            free_models: Vec::new(),
            tiers: ModelTiers {
                basic: "haiku".to_string(),
                intermediate: "sonnet".to_string(),
                advanced: "opus".to_string(),
            },
            supports_mcp: true,
            tool_transport: Some(ToolTransport::McpNative),
            has_native_web_search: true,
            supports_sandbox: true,
            reserved_flags: vec_str(&[
                "-p",
                "--output-format",
                "--input-format",
                "--model",
                "--tools",
                "--allowedTools",
                "--mcp-config",
                "--permission-mode",
                "--append-system-prompt",
                "--resume",
            ]),
            rate_limit_patterns: default_rate_limits.clone(),
            model_unavailable_patterns: default_model_unavailable.clone(),
            discovery: None,
            generic: None,
            model_grouping: ModelGroupingMode::Flat,
            effort: Some(ReasoningEffortSpec {
                levels: vec_str(&["low", "medium", "high", "max"]),
                default_level: Some("medium".to_string()),
                mode: EffortMode::Flag,
                suffix_separator: None,
                flag_args: vec_str(&["--effort", "{effort}"]),
                value_map: BTreeMap::new(),
                apply_to_all_models: true,
                model_rules: vec![ModelEffortRule {
                    pattern: "haiku".to_string(),
                    levels: vec_str(&["low", "medium", "high"]),
                }],
            }),
            auth_probe: Some(ProviderAuthProbe {
                env_vars: vec_str(&["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY"]),
                credential_files: vec_str(&[
                    ".claude/.credentials.json",
                    ".claude/credentials.json",
                ]),
                free_without_login: false,
            }),
            auth_flows: vec![
                ProviderAuthFlowSpec {
                    id: "browser".to_string(),
                    kind: AuthFlowKind::Browser,
                    label: "Entrar no navegador".to_string(),
                    description: Some("Abre o login OAuth oficial do Claude Code.".to_string()),
                    command_args: vec_str(&["auth", "login"]),
                    env_var: None,
                    sensitive: false,
                    supports_app_server_rpc: false,
                },
                ProviderAuthFlowSpec {
                    id: "paste-code".to_string(),
                    kind: AuthFlowKind::PasteCode,
                    label: "Colar código de autenticação".to_string(),
                    description: Some("Para sessões headless ou remotas via --claudeai.".to_string()),
                    command_args: vec_str(&["auth", "login", "--claudeai"]),
                    env_var: None,
                    sensitive: false,
                    supports_app_server_rpc: false,
                },
                ProviderAuthFlowSpec {
                    id: "api-key".to_string(),
                    kind: AuthFlowKind::ApiKey,
                    label: "Chave de API (ANTHROPIC_API_KEY)".to_string(),
                    description: Some("Salva no cofre seguro do SO sem expor ao frontend.".to_string()),
                    command_args: Vec::new(),
                    env_var: Some("ANTHROPIC_API_KEY".to_string()),
                    sensitive: true,
                    supports_app_server_rpc: false,
                },
            ],
            logout: Some(ProviderLogoutSpec {
                command_args: vec_str(&["auth", "logout"]),
                shares_terminal_login: true,
                warning: Some("Esta CLI compartilha o login do seu terminal. Desconectar encerrará a sessão no terminal também.".to_string()),
                clear_env_vars: vec_str(&["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"]),
            }),
            env_presets: vec![
                ProviderEnvPreset {
                    key: "ANTHROPIC_BASE_URL".to_string(),
                    label: "Base URL / Gateway Anthropic".to_string(),
                    placeholder: Some("https://api.anthropic.com".to_string()),
                    sensitive: false,
                    description: Some("Endpoint compatível opcional para proxy ou gateway.".to_string()),
                },
                ProviderEnvPreset {
                    key: "ANTHROPIC_API_KEY".to_string(),
                    label: "Chave de API Anthropic".to_string(),
                    placeholder: Some("sk-ant-...".to_string()),
                    sensitive: true,
                    description: Some("Armazenada no cofre seguro do sistema operacional.".to_string()),
                },
            ],
            auth_diagnostics: Some(default_auth_diagnostics()),
            install_hint: Some("npm install -g @anthropic-ai/claude-code".to_string()),
            connect_hint: Some("claude auth login".to_string()),
            badge_code: Some("CC".to_string()),
            display_order: Some(1),
            builtin_seed: true,
        },
        ProviderConfig {
            id: "codex".to_string(),
            label: "Codex".to_string(),
            enabled: true,
            disabled_reason: None,
            protocol: ProviderProtocol::CodexAppServer,
            default_command: "codex".to_string(),
            default_model: "gpt-6-luna".to_string(),
            models: vec_str(&["gpt-6-luna", "gpt-5.6-terra", "gpt-5.6-luna"]),
            free_models: Vec::new(),
            tiers: ModelTiers {
                basic: "gpt-5.6-luna".to_string(),
                intermediate: "gpt-5.6-terra".to_string(),
                advanced: "gpt-6-luna".to_string(),
            },
            supports_mcp: true,
            tool_transport: Some(ToolTransport::McpNative),
            has_native_web_search: true,
            supports_sandbox: true,
            reserved_flags: vec_str(&[
                "--json",
                "-m",
                "--model",
                "-s",
                "--sandbox",
                "-C",
                "--cd",
                "--add-dir",
                "--dangerously-bypass-approvals-and-sandbox",
                "-c",
                "--config",
                "--approve-for-me",
            ]),
            rate_limit_patterns: default_rate_limits.clone(),
            model_unavailable_patterns: default_model_unavailable.clone(),
            discovery: Some(ModelDiscoveryConfig {
                args: Vec::new(),
                json_path: None,
                cache_file: Some(".codex/models_cache.json".to_string()),
            }),
            generic: None,
            model_grouping: ModelGroupingMode::Flat,
            effort: Some(ReasoningEffortSpec {
                levels: vec_str(&["low", "medium", "high", "max"]),
                default_level: Some("medium".to_string()),
                mode: EffortMode::Flag,
                suffix_separator: None,
                flag_args: vec_str(&["-c", "model_reasoning_effort=\"{effort}\""]),
                value_map: codex_effort_map,
                apply_to_all_models: true,
                model_rules: Vec::new(),
            }),
            auth_probe: Some(ProviderAuthProbe {
                env_vars: vec_str(&["OPENAI_API_KEY", "CODEX_API_KEY"]),
                credential_files: vec_str(&[".codex/auth.json", ".codex/credentials.json"]),
                free_without_login: false,
            }),
            auth_flows: vec![
                ProviderAuthFlowSpec {
                    id: "browser".to_string(),
                    kind: AuthFlowKind::Browser,
                    label: "Entrar no navegador".to_string(),
                    description: Some("Login oficial ChatGPT / OpenAI via navegador.".to_string()),
                    command_args: vec_str(&["login"]),
                    env_var: None,
                    sensitive: false,
                    supports_app_server_rpc: true,
                },
                ProviderAuthFlowSpec {
                    id: "device-code".to_string(),
                    kind: AuthFlowKind::DeviceCode,
                    label: "Código de dispositivo (device code)".to_string(),
                    description: Some("Exibe link e código curto para autorizar em outro dispositivo.".to_string()),
                    command_args: vec_str(&["login", "--device-auth"]),
                    env_var: None,
                    sensitive: false,
                    supports_app_server_rpc: false,
                },
                ProviderAuthFlowSpec {
                    id: "api-key".to_string(),
                    kind: AuthFlowKind::ApiKey,
                    label: "Chave de API (OPENAI_API_KEY)".to_string(),
                    description: Some("Salva no cofre seguro do SO sem expor ao frontend.".to_string()),
                    command_args: Vec::new(),
                    env_var: Some("OPENAI_API_KEY".to_string()),
                    sensitive: true,
                    supports_app_server_rpc: false,
                },
            ],
            logout: Some(ProviderLogoutSpec {
                command_args: vec_str(&["logout"]),
                shares_terminal_login: true,
                warning: Some("Esta CLI compartilha o login do seu terminal. Desconectar encerrará a sessão do Codex no terminal.".to_string()),
                clear_env_vars: vec_str(&["OPENAI_API_KEY", "CODEX_API_KEY"]),
            }),
            env_presets: vec![
                ProviderEnvPreset {
                    key: "OPENAI_BASE_URL".to_string(),
                    label: "Base URL / Gateway OpenAI".to_string(),
                    placeholder: Some("https://api.openai.com/v1".to_string()),
                    sensitive: false,
                    description: Some("Endpoint compatível opcional para gateway.".to_string()),
                },
                ProviderEnvPreset {
                    key: "OPENAI_API_KEY".to_string(),
                    label: "Chave de API OpenAI".to_string(),
                    placeholder: Some("sk-...".to_string()),
                    sensitive: true,
                    description: Some("Armazenada no cofre seguro do sistema operacional.".to_string()),
                },
            ],
            auth_diagnostics: Some(default_auth_diagnostics()),
            install_hint: Some("npm install -g @openai/codex".to_string()),
            connect_hint: Some("codex login".to_string()),
            badge_code: Some("CX".to_string()),
            display_order: Some(2),
            builtin_seed: true,
        },
        ProviderConfig {
            id: "opencode".to_string(),
            label: "OpenCode".to_string(),
            enabled: true,
            disabled_reason: None,
            protocol: ProviderProtocol::Acp,
            default_command: "opencode".to_string(),
            default_model: "openai/gpt-6-astra".to_string(),
            models: vec_str(&[
                "opencode/big-pickle",
                "openai/gpt-6-astra",
                "openai/gpt-5.6-luna",
                "openai/gpt-5.4-mini",
            ]),
            free_models: vec_str(&["opencode/big-pickle"]),
            tiers: ModelTiers {
                basic: "openai/gpt-5.4-mini".to_string(),
                intermediate: "openai/gpt-5.6-luna".to_string(),
                advanced: "openai/gpt-6-astra".to_string(),
            },
            supports_mcp: true,
            tool_transport: Some(ToolTransport::McpNative),
            has_native_web_search: false,
            supports_sandbox: true,
            reserved_flags: vec_str(&[
                "--pure",
                "--format",
                "-m",
                "--model",
                "--dir",
                "--auto",
                "-s",
                "--session",
                "-c",
                "--continue",
            ]),
            rate_limit_patterns: default_rate_limits.clone(),
            model_unavailable_patterns: default_model_unavailable.clone(),
            discovery: Some(ModelDiscoveryConfig {
                args: vec_str(&["models"]),
                json_path: None,
                cache_file: None,
            }),
            generic: None,
            model_grouping: ModelGroupingMode::ByPrefixFreeFirst,
            effort: Some(ReasoningEffortSpec {
                levels: vec_str(&["low", "medium", "high", "max"]),
                default_level: Some("medium".to_string()),
                mode: EffortMode::ModelSuffix,
                suffix_separator: Some("/".to_string()),
                flag_args: Vec::new(),
                value_map: BTreeMap::new(),
                apply_to_all_models: false,
                model_rules: Vec::new(),
            }),
            auth_probe: Some(ProviderAuthProbe {
                env_vars: vec_str(&["OPENCODE_API_KEY"]),
                credential_files: vec_str(&[
                    ".local/share/opencode/auth.json",
                    ".config/opencode/auth.json",
                ]),
                free_without_login: true,
            }),
            auth_flows: vec![
                ProviderAuthFlowSpec {
                    id: "free-no-login".to_string(),
                    kind: AuthFlowKind::FreeNoLogin,
                    label: "Usar modo gratuito (sem login)".to_string(),
                    description: Some("Modelos gratuitos disponíveis imediatamente sem conta.".to_string()),
                    command_args: Vec::new(),
                    env_var: None,
                    sensitive: false,
                    supports_app_server_rpc: false,
                },
                ProviderAuthFlowSpec {
                    id: "api-key".to_string(),
                    kind: AuthFlowKind::ApiKey,
                    label: "Chave OpenCode Go (OPENCODE_API_KEY)".to_string(),
                    description: Some("Armazenada no cofre seguro do SO; nunca retorna ao frontend.".to_string()),
                    command_args: Vec::new(),
                    env_var: Some("OPENCODE_API_KEY".to_string()),
                    sensitive: true,
                    supports_app_server_rpc: false,
                },
                ProviderAuthFlowSpec {
                    id: "browser".to_string(),
                    kind: AuthFlowKind::Browser,
                    label: "Conectar via opencode auth login".to_string(),
                    description: Some("Inicia o fluxo oficial de autenticação do OpenCode.".to_string()),
                    command_args: vec_str(&["auth", "login"]),
                    env_var: None,
                    sensitive: false,
                    supports_app_server_rpc: false,
                },
            ],
            logout: Some(ProviderLogoutSpec {
                command_args: vec_str(&["auth", "logout"]),
                shares_terminal_login: true,
                warning: Some("Remove a chave salva e encerra o login compartilhado do OpenCode no terminal.".to_string()),
                clear_env_vars: vec_str(&["OPENCODE_API_KEY"]),
            }),
            env_presets: vec![
                ProviderEnvPreset {
                    key: "OPENCODE_API_KEY".to_string(),
                    label: "Chave OpenCode Go".to_string(),
                    placeholder: Some("oc_...".to_string()),
                    sensitive: true,
                    description: Some("Armazenada no cofre seguro do sistema operacional.".to_string()),
                },
                ProviderEnvPreset {
                    key: "OPENAI_BASE_URL".to_string(),
                    label: "Gateway / Base URL".to_string(),
                    placeholder: Some("https://...".to_string()),
                    sensitive: false,
                    description: Some("Endpoint compatível opcional.".to_string()),
                },
            ],
            auth_diagnostics: Some(default_auth_diagnostics()),
            install_hint: Some("npm install -g opencode-ai".to_string()),
            connect_hint: Some("opencode auth login".to_string()),
            badge_code: Some("OC".to_string()),
            display_order: Some(3),
            builtin_seed: true,
        },
        ProviderConfig {
            id: "antigravity".to_string(),
            label: "Gemini".to_string(),
            enabled: true,
            disabled_reason: None,
            protocol: ProviderProtocol::Acp,
            default_command: "agy".to_string(),
            default_model: "gemini-4-hydrogen-medium".to_string(),
            models: vec_str(&[
                "gemini-4-hydrogen-medium",
                "gemini-4-neon-medium",
                "gemini-4-argon-medium",
                "gemini-3.8-flash-medium",
            ]),
            free_models: Vec::new(),
            tiers: ModelTiers {
                basic: "gemini-3.8-flash-medium".to_string(),
                intermediate: "gemini-4-argon-medium".to_string(),
                advanced: "gemini-4-hydrogen-medium".to_string(),
            },
            supports_mcp: true,
            tool_transport: Some(ToolTransport::McpNative),
            has_native_web_search: true,
            supports_sandbox: true,
            reserved_flags: vec_str(&[
                "-p",
                "--print",
                "--prompt",
                "--output-format",
                "--input-format",
                "--model",
                "--sandbox",
                "--mode",
                "--dangerously-skip-permissions",
                "--add-dir",
                "--conversation",
                "-c",
                "--continue",
            ]),
            rate_limit_patterns: default_rate_limits,
            model_unavailable_patterns: default_model_unavailable,
            discovery: Some(ModelDiscoveryConfig {
                args: vec_str(&["models"]),
                json_path: None,
                cache_file: None,
            }),
            generic: None,
            model_grouping: ModelGroupingMode::Flat,
            effort: Some(ReasoningEffortSpec {
                levels: vec_str(&["low", "medium", "high", "max"]),
                default_level: Some("medium".to_string()),
                mode: EffortMode::ModelSuffix,
                suffix_separator: Some("-".to_string()),
                flag_args: Vec::new(),
                value_map: BTreeMap::new(),
                apply_to_all_models: true,
                model_rules: Vec::new(),
            }),
            auth_probe: Some(ProviderAuthProbe {
                env_vars: vec_str(&["GEMINI_API_KEY"]),
                credential_files: vec_str(&[
                    ".gemini/antigravity-oauth-token",
                    ".gemini/antigravity-acp/antigravity-oauth-token",
                    ".gemini/antigravity-cli/antigravity-oauth-token",
                    ".gemini/oauth_creds.json",
                ]),
                free_without_login: false,
            }),
            auth_flows: vec![
                ProviderAuthFlowSpec {
                    id: "browser".to_string(),
                    kind: AuthFlowKind::Browser,
                    label: "Entrar com OAuth (acp --login)".to_string(),
                    description: Some("Fluxo OAuth oficial da CLI Gemini (agy).".to_string()),
                    command_args: vec_str(&["acp", "--login"]),
                    env_var: None,
                    sensitive: false,
                    supports_app_server_rpc: false,
                },
                ProviderAuthFlowSpec {
                    id: "paste-code".to_string(),
                    kind: AuthFlowKind::PasteCode,
                    label: "Colar código OAuth".to_string(),
                    description: Some("Útil no Windows/headless quando o navegador não retorna ao app.".to_string()),
                    command_args: vec_str(&["acp", "--login"]),
                    env_var: None,
                    sensitive: false,
                    supports_app_server_rpc: false,
                },
                ProviderAuthFlowSpec {
                    id: "api-key".to_string(),
                    kind: AuthFlowKind::ApiKey,
                    label: "Chave GEMINI_API_KEY".to_string(),
                    description: Some("Armazenada no cofre seguro do SO.".to_string()),
                    command_args: Vec::new(),
                    env_var: Some("GEMINI_API_KEY".to_string()),
                    sensitive: true,
                    supports_app_server_rpc: false,
                },
            ],
            logout: Some(ProviderLogoutSpec {
                command_args: vec_str(&["acp", "--logout"]),
                shares_terminal_login: true,
                warning: Some("Esta CLI compartilha o login do seu terminal. Desconectar encerrará a sessão Gemini no terminal.".to_string()),
                clear_env_vars: vec_str(&["GEMINI_API_KEY"]),
            }),
            env_presets: vec![
                ProviderEnvPreset {
                    key: "AGY_LLM_GATEWAY_URL".to_string(),
                    label: "Gateway Gemini (AGY_LLM_GATEWAY_URL)".to_string(),
                    placeholder: Some("https://...".to_string()),
                    sensitive: false,
                    description: Some("Gateway opcional para requisições da CLI agy.".to_string()),
                },
                ProviderEnvPreset {
                    key: "GEMINI_API_KEY".to_string(),
                    label: "Chave de API Gemini".to_string(),
                    placeholder: Some("AIza...".to_string()),
                    sensitive: true,
                    description: Some("Armazenada no cofre seguro do sistema operacional.".to_string()),
                },
            ],
            auth_diagnostics: Some(default_auth_diagnostics()),
            install_hint: Some("Instale a CLI oficial do Gemini (agy)".to_string()),
            connect_hint: Some("agy acp --login".to_string()),
            badge_code: Some("GM".to_string()),
            display_order: Some(4),
            builtin_seed: true,
        },
        ProviderConfig {
            id: "gemini-cli".to_string(),
            label: "Gemini CLI".to_string(),
            enabled: true,
            disabled_reason: None,
            protocol: ProviderProtocol::Acp,
            default_command: "gemini".to_string(),
            default_model: "gemini-2.5-pro".to_string(),
            models: vec_str(&["gemini-2.5-pro", "gemini-2.5-flash"]),
            free_models: Vec::new(),
            tiers: ModelTiers {
                basic: "gemini-2.5-flash".to_string(),
                intermediate: "gemini-2.5-pro".to_string(),
                advanced: "gemini-2.5-pro".to_string(),
            },
            supports_mcp: true,
            tool_transport: Some(ToolTransport::McpNative),
            has_native_web_search: true,
            supports_sandbox: true,
            reserved_flags: vec_str(&["--model", "--experimental-acp"]),
            rate_limit_patterns: default_rate_limit_patterns(),
            model_unavailable_patterns: vec_str(&[
                "model_not_found",
                "does not have access to",
                "not available for your account",
                "model is not supported",
            ]),
            discovery: None,
            generic: None,
            model_grouping: ModelGroupingMode::Flat,
            effort: None,
            auth_probe: Some(ProviderAuthProbe {
                env_vars: vec_str(&["GEMINI_API_KEY"]),
                credential_files: vec_str(&[".gemini/oauth_creds.json"]),
                free_without_login: false,
            }),
            auth_flows: vec![ProviderAuthFlowSpec {
                id: "api-key".to_string(),
                kind: AuthFlowKind::ApiKey,
                label: "Chave GEMINI_API_KEY".to_string(),
                description: Some("Armazenada no cofre seguro do SO.".to_string()),
                command_args: Vec::new(),
                env_var: Some("GEMINI_API_KEY".to_string()),
                sensitive: true,
                supports_app_server_rpc: false,
            }],
            logout: None,
            env_presets: vec![ProviderEnvPreset {
                key: "GEMINI_API_KEY".to_string(),
                label: "Chave de API Gemini".to_string(),
                placeholder: Some("AIza...".to_string()),
                sensitive: true,
                description: Some("Armazenada no cofre seguro do sistema operacional.".to_string()),
            }],
            auth_diagnostics: Some(default_auth_diagnostics()),
            install_hint: Some("npm install -g @google/gemini-cli".to_string()),
            connect_hint: Some("gemini".to_string()),
            badge_code: Some("GC".to_string()),
            display_order: Some(5),
            builtin_seed: true,
        },
    ]
}

fn default_auth_diagnostics() -> ProviderAuthDiagnosticRules {
    ProviderAuthDiagnosticRules {
        version_args: vec_str(&["--version"]),
        unauthorized_401_patterns: vec_str(&[
            "401",
            "unauthorized",
            "invalid api key",
            "invalid_api_key",
            "authentication_error",
            "invalid token",
            "chave inválida",
        ]),
        forbidden_403_patterns: vec_str(&[
            "403",
            "forbidden",
            "permission_error",
            "plan inactive",
            "plano inativo",
            "subscription",
            "billing",
            "vpn",
            "access denied",
        ]),
        incompatible_patterns: vec_str(&[
            "settings.json",
            "database",
            "migration",
            "schema version",
            "newer version",
            "incompatible",
            "unsupported version",
        ]),
        unauthorized_401_hint: Some(
            "Credencial recusada (401). Verifique se a chave ou sessão ainda é válida.".to_string(),
        ),
        forbidden_403_hint: Some(
            "Requisição recusada (403): verifique plano ativo, permissões da conta ou rede/VPN."
                .to_string(),
        ),
    }
}

fn vec_str(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

fn load_failed(file: &Path, detail: impl Display) -> ProviderError {
    ProviderError::LoadFailed(format!(
        "Não foi possível carregar os provedores de {}: {detail}.",
        file.display()
    ))
}

fn read_or_seed(dir: &Path, file: &Path) -> Result<Vec<ProviderConfig>, ProviderError> {
    if !file.exists() {
        let seeds = initial_providers();
        fs::create_dir_all(dir).map_err(|error| load_failed(file, error))?;
        write_file(file, &seeds).map_err(|detail| load_failed(file, detail))?;
        return Ok(seeds);
    }
    let text = fs::read_to_string(file).map_err(|error| load_failed(file, error))?;
    let raw_json: Option<serde_json::Value> = serde_json::from_str(&text).ok();
    let parsed: ProvidersFile =
        serde_json::from_str(&text).map_err(|error| load_failed(file, error))?;
    if parsed.version != FILE_VERSION {
        return Err(load_failed(
            file,
            format!("versão {} desconhecida", parsed.version),
        ));
    }
    let mut providers = parsed.providers;
    let defaults = default_rate_limit_patterns();
    let seeds = initial_providers();
    let mut updated = false;
    for provider in &mut providers {
        if !provider.builtin_seed {
            continue;
        }
        let has_native_field = raw_json
            .as_ref()
            .and_then(|v| v.get("providers"))
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter()
                    .find(|item| item.get("id").and_then(|id| id.as_str()) == Some(provider.id.as_str()))
            })
            .is_some_and(|item| item.get("hasNativeWebSearch").is_some());
        for pattern in &defaults {
            if !provider.rate_limit_patterns.iter().any(|p| p == pattern) {
                provider.rate_limit_patterns.push(pattern.clone());
                updated = true;
            }
        }
        if let Some(seed) = seeds.iter().find(|s| s.id == provider.id) {
            if provider.protocol != seed.protocol {
                provider.protocol = seed.protocol;
                updated = true;
            }
            if provider.supports_mcp != seed.supports_mcp {
                provider.supports_mcp = seed.supports_mcp;
                updated = true;
            }
            if provider.tool_transport != seed.tool_transport {
                provider.tool_transport = seed.tool_transport;
                updated = true;
            }
            if !has_native_field && provider.has_native_web_search != seed.has_native_web_search {
                provider.has_native_web_search = seed.has_native_web_search;
                updated = true;
            }
            if provider.id == "antigravity" && provider.label.eq_ignore_ascii_case("Antigravity") {
                provider.label = seed.label.clone();
                updated = true;
            }
            if provider.effort.is_none() && seed.effort.is_some() {
                provider.effort = seed.effort.clone();
                updated = true;
            }
            if provider.auth_probe.is_none() && seed.auth_probe.is_some() {
                provider.auth_probe = seed.auth_probe.clone();
                updated = true;
            }
            if provider.auth_flows.is_empty() && !seed.auth_flows.is_empty() {
                provider.auth_flows = seed.auth_flows.clone();
                updated = true;
            }
            if provider.logout.is_none() && seed.logout.is_some() {
                provider.logout = seed.logout.clone();
                updated = true;
            }
            if provider.env_presets.is_empty() && !seed.env_presets.is_empty() {
                provider.env_presets = seed.env_presets.clone();
                updated = true;
            }
            if provider.auth_diagnostics.is_none() && seed.auth_diagnostics.is_some() {
                provider.auth_diagnostics = seed.auth_diagnostics.clone();
                updated = true;
            }
            if provider.install_hint.is_none() && seed.install_hint.is_some() {
                provider.install_hint = seed.install_hint.clone();
                updated = true;
            }
            if provider.connect_hint.is_none() && seed.connect_hint.is_some() {
                provider.connect_hint = seed.connect_hint.clone();
                updated = true;
            }
            if provider.badge_code.is_none() && seed.badge_code.is_some() {
                provider.badge_code = seed.badge_code.clone();
                updated = true;
            }
            if provider.display_order.is_none() && seed.display_order.is_some() {
                provider.display_order = seed.display_order;
                updated = true;
            }
            if provider.model_grouping == ModelGroupingMode::Flat
                && seed.model_grouping != ModelGroupingMode::Flat
            {
                provider.model_grouping = seed.model_grouping;
                updated = true;
            }
        }
    }
    if updated {
        write_file(file, &providers).map_err(|detail| load_failed(file, detail))?;
    }
    Ok(providers)
}

fn write_file(file: &Path, providers: &[ProviderConfig]) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&ProvidersFile {
        version: FILE_VERSION,
        providers: providers.to_vec(),
    })
    .map_err(|error| error.to_string())?;
    write_atomic(file, PROVIDERS_FILE_TMP, &text)
}

pub fn parse_models_lines(output: &str) -> Vec<String> {
    let mut models = Vec::new();
    for raw in output.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("---")
            || trimmed.starts_with("===")
            || trimmed.ends_with(':')
        {
            continue;
        }
        if let Some(token) = trimmed.split_whitespace().next() {
            if !token.is_empty() && !models.iter().any(|existing| existing == token) {
                models.push(token.to_string());
            }
        }
    }
    models
}

pub fn parse_codex_models_cache(json_text: &str) -> Result<Vec<String>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json_text).map_err(|error| format!("JSON inválido: {error}"))?;
    let items = if let Some(array) = value.as_array() {
        array
    } else if let Some(array) = value.get("models").and_then(|v| v.as_array()) {
        array
    } else if let Some(array) = value.get("data").and_then(|v| v.as_array()) {
        array
    } else {
        return Err("Formato de models_cache.json sem array de modelos.".to_string());
    };
    Ok(extract_model_ids(items))
}

pub fn parse_json_models(json_text: &str, json_path: Option<&str>) -> Result<Vec<String>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json_text).map_err(|error| format!("JSON inválido: {error}"))?;
    let mut current = &value;
    if let Some(path) = json_path.filter(|p| !p.trim().is_empty()) {
        for segment in path.split('.') {
            current = current
                .get(segment)
                .ok_or_else(|| format!("Caminho JSON '{path}' não encontrado."))?;
        }
    }
    let items = current
        .as_array()
        .ok_or_else(|| "Resposta JSON não contém um array de modelos.".to_string())?;
    Ok(extract_model_ids(items))
}

#[cfg(test)]
#[path = "../tests/provider_connection_tests.rs"]
mod provider_connection_tests;

fn extract_model_ids(items: &[serde_json::Value]) -> Vec<String> {
    let mut models = Vec::new();
    for item in items {
        let candidate = item
            .as_str()
            .or_else(|| item.get("slug").and_then(|v| v.as_str()))
            .or_else(|| item.get("id").and_then(|v| v.as_str()))
            .or_else(|| item.get("name").and_then(|v| v.as_str()));
        if let Some(name) = candidate.map(str::trim).filter(|s| !s.is_empty()) {
            if !models.iter().any(|existing| existing == name) {
                models.push(name.to_string());
            }
        }
    }
    models
}

#[cfg(test)]
mod effort_ladder_tests {
    use super::*;

    fn levels(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn supported_level_is_kept() {
        assert_eq!(nearest_supported_effort("high", &levels(&["low", "high"])).as_deref(), Some("high"));
    }

    #[test]
    fn unsupported_level_falls_to_nearest_and_ties_go_lower() {
        let provider = levels(&["low", "medium", "high"]);
        assert_eq!(nearest_supported_effort("max", &provider).as_deref(), Some("high"));
        assert_eq!(nearest_supported_effort("xhigh", &provider).as_deref(), Some("high"));
        let sparse = levels(&["low", "high"]);
        assert_eq!(nearest_supported_effort("medium", &sparse).as_deref(), Some("low"));
    }

    #[test]
    fn xhigh_is_not_collapsed_into_max() {
        assert_eq!(normalize_reasoning_effort(Some("xhigh")).as_deref(), Some("xhigh"));
    }

    #[test]
    fn unknown_level_is_dropped_instead_of_guessed() {
        assert_eq!(nearest_supported_effort("turbo", &levels(&["low", "high"])), None);
    }
}
