use std::fmt::{self, Display};

use serde::{Deserialize, Serialize};

use crate::orchestrator::fallback::LlmTarget;
use crate::providers::{
    ModelGroupingMode, ModelTier, ModelTiers, ReasoningEffortSpec, ToolTransport,
};

use super::catalog::{ADVISOR, ARGO, EMBER, LUMEN};
use super::naming::{canonical_agent_id, is_agent_id};

pub(super) const VALID_NOTIFICATION_MODES: [&str; 3] = ["default", "needs_me", "mute"];
pub(super) const VALID_BACKUP_MODES: [&str; 3] = ["ask", "auto", "global"];

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Agent(pub(super) String);

impl<'de> Deserialize<'de> for Agent {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(|raw| Agent(canonical_agent_id(&raw)))
    }
}

impl Agent {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn ember() -> Agent {
        Agent(EMBER.to_string())
    }

    // Ember orquestra e o Advisor consulta: nenhum dos dois ocupa posição, lidera time nem recebe cards.
    pub fn is_outside_map(&self) -> bool {
        self.0 == EMBER || self.0 == ADVISOR
    }

    pub fn advisor() -> Agent {
        Agent(ADVISOR.to_string())
    }

    pub fn argo() -> Agent {
        Agent(ARGO.to_string())
    }

    pub fn lumen() -> Agent {
        Agent(LUMEN.to_string())
    }

    pub(crate) fn from_stored(id: &str) -> Option<Agent> {
        let id = canonical_agent_id(id);
        is_agent_id(&id).then_some(Agent(id))
    }
}

impl Display for Agent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentProfile {
    pub id: Agent,
    pub name: String,
    // Nome do papel no momento em que foi gravado, para exibição; a referência é `role_id`.
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_id: Option<String>,
    pub avatar: String,
    pub cli: String,
    pub model: String,
    #[serde(default)]
    pub model_tier: Option<ModelTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub follow_default_llm: bool,
    #[serde(default)]
    pub fallback: Vec<LlmTarget>,
    // Modelo do agente manual no modo Econômico; vazio mantém o modelo do perfil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub economy_model: Option<LlmTarget>,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub builtin: bool,
    // Vem do mapa de instruções do registro, não do registro de cada agente; vazio quando não há.
    #[serde(default)]
    pub extra_instructions: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_color: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_dirs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notification_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_mode: Option<String>,
}

impl AgentProfile {
    // Agente que só existe numa thread: sem provedor próprio, segue o padrão do app.
    pub fn for_thread(id: &str, cli: &str, model: &str) -> Self {
        Self {
            id: Agent::from_stored(id).unwrap_or_else(Agent::ember),
            name: id.to_string(),
            role: String::new(),
            role_id: None,
            avatar: String::new(),
            cli: cli.to_string(),
            model: model.to_string(),
            model_tier: None,
            reasoning_effort: None,
            follow_default_llm: cli.is_empty(),
            fallback: Vec::new(),
            economy_model: None,
            command: String::new(),
            builtin: false,
            extra_instructions: String::new(),
            title: None,
            description: None,
            chat_color: None,
            extra_dirs: Vec::new(),
            notification_mode: None,
            backup_mode: None,
        }
    }

    // Provedor e modelo escolhidos na thread valem no lugar dos do perfil, que nunca se misturam com eles.
    pub fn running_on(mut self, cli: &str, model: &str) -> Self {
        self.cli = cli.to_string();
        self.model = model.to_string();
        self.model_tier = None;
        self.reasoning_effort = None;
        self.follow_default_llm = false;
        self.economy_model = None;
        self.command = String::new();
        self
    }

    pub fn uses_provider(&self, id: &str) -> bool {
        self.cli == id
            || (!self.follow_default_llm
                && self.economy_model.as_ref().is_some_and(|target| target.cli == id))
    }

    pub fn has_own_llm(&self) -> bool {
        self.follow_default_llm || !self.cli.trim().is_empty()
    }
}

pub(super) fn default_follow_default_llm() -> bool {
    true
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentDraft {
    pub name: String,
    pub role: String,
    #[serde(default)]
    pub role_id: Option<String>,
    pub avatar: String,
    pub cli: String,
    pub model: String,
    #[serde(default)]
    pub model_tier: Option<ModelTier>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default = "default_follow_default_llm")]
    pub follow_default_llm: bool,
    #[serde(default)]
    pub fallback: Vec<LlmTarget>,
    #[serde(default)]
    pub economy_model: Option<LlmTarget>,
    pub command: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub chat_color: Option<String>,
    #[serde(default)]
    pub extra_dirs: Vec<String>,
    #[serde(default)]
    pub notification_mode: Option<String>,
    #[serde(default)]
    pub backup_mode: Option<String>,
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationKind {
    TurnFinished,
    NeedsUser,
}

/// Avalia se uma notificação nativa deve ser disparada para o agente conforme `notification_mode`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn should_notify_agent(profile: Option<&AgentProfile>, kind: NotificationKind) -> bool {
    match profile.and_then(|p| p.notification_mode.as_deref()) {
        Some("mute") => false,
        Some("needs_me") => kind == NotificationKind::NeedsUser,
        _ => true,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltinOverride {
    #[serde(default)]
    pub cli: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub model_tier: Option<ModelTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub fallback: Vec<LlmTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_default_llm: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub economy_model: Option<LlmTarget>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CliPreset {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
    pub models: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub free_models: Vec<String>,
    pub default_model: String,
    pub default_command: String,
    pub tiers: ModelTiers,
    pub supports_mcp: bool,
    pub tool_transport: ToolTransport,
    pub has_native_web_search: bool,
    pub supports_sandbox: bool,
    pub model_grouping: ModelGroupingMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<ReasoningEffortSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_order: Option<u32>,
    pub builtin_seed: bool,
}

#[cfg_attr(not(test), allow(dead_code))] // usado só nos testes
pub fn presets() -> Vec<CliPreset> {
    crate::providers::initial_presets()
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamListing {
    pub agents: Vec<AgentProfile>,
    pub presets: Vec<CliPreset>,
}

impl AgentDraft {
    pub(super) fn from_profile(profile: &AgentProfile, command: String) -> AgentDraft {
        AgentDraft {
            name: profile.name.clone(),
            role: profile.role.clone(),
            role_id: profile.role_id.clone(),
            avatar: profile.avatar.clone(),
            cli: profile.cli.clone(),
            model: profile.model.clone(),
            model_tier: profile.model_tier,
            reasoning_effort: profile.reasoning_effort.clone(),
            follow_default_llm: profile.follow_default_llm,
            fallback: profile.fallback.clone(),
            economy_model: profile.economy_model.clone(),
            command,
            title: profile.title.clone(),
            description: profile.description.clone(),
            chat_color: profile.chat_color.clone(),
            extra_dirs: profile.extra_dirs.clone(),
            notification_mode: profile.notification_mode.clone(),
            backup_mode: profile.backup_mode.clone(),
        }
    }
}

impl AgentProfile {
    // Membro do elenco sem LLM próprio: segue o padrão até o usuário configurar.
    pub(super) fn roster_member(id: Agent, name: &str, role: &str, avatar: String, tier: ModelTier) -> AgentProfile {
        AgentProfile {
            id,
            name: name.to_string(),
            role: role.to_string(),
            role_id: None,
            avatar,
            cli: String::new(),
            model: String::new(),
            model_tier: Some(tier),
            reasoning_effort: None,
            follow_default_llm: true,
            fallback: Vec::new(),
            economy_model: None,
            command: String::new(),
            builtin: false,
            extra_instructions: String::new(),
            title: None,
            description: None,
            chat_color: None,
            extra_dirs: Vec::new(),
            notification_mode: None,
            backup_mode: None,
        }
    }
}
