use crate::i18n::{self, Locale};
use crate::providers::ModelTier;

use super::model::{Agent, AgentProfile};
use super::naming::name_key;

// Ids antigos ficam reservados: a rotina de renomeação dos dados roda a cada início e não pode alcançar um agente novo.
pub(super) const RESERVED_IDS: [&str; 13] = [
    "todos", "time", "user", "voce", "davi", "nina", "teo", "rui",
    "axiom", "vexa", "kairo", "sentry", "oracle",
];
pub(super) const EMBER: &str = "ember";
pub(super) const ADVISOR: &str = "advisor";
pub(super) const ARGO: &str = "argo";
pub(super) const LUMEN: &str = "lumen";

pub(super) const INITIAL_AGENTS: [(&str, &str, &str); 5] = [
    ("Argo", "agents.catalog.roles.techLead", "quarzo"),
    ("Lumen", "agents.catalog.roles.frontend", "lume"),
    ("Flint", "agents.catalog.roles.backend", "vesper"),
    ("Vigil", "agents.catalog.roles.qa", "selene"),
    ("Scout", "agents.catalog.roles.researcher", "ambar-ouro"),
];

// Id antigo → id novo, nos dados gravados. A mesma tabela alimenta a rotina de migração do banco.
pub(crate) const AGENT_ID_RENAMES: [(&str, &str); 10] = [
    ("iara", EMBER),
    ("davi", LUMEN),
    ("nina", "flint"),
    ("teo", "vigil"),
    ("rui", "scout"),
    ("axiom", ARGO),
    ("vexa", LUMEN),
    ("kairo", "flint"),
    ("sentry", "vigil"),
    ("oracle", "scout"),
];

pub(super) fn default_instructions(id: &Agent, locale: Locale) -> &'static str {
    if *id == Agent::ember() {
        i18n::text(locale, "agents.catalog.ember.instructions")
    } else if *id == Agent::advisor() {
        i18n::text(locale, "agents.catalog.advisor.instructions")
    } else {
        ""
    }
}

// Orquestrador precisa delegar por ferramentas; o Advisor só responde texto.
pub(super) fn requires_tools(id: &Agent) -> bool {
    *id == Agent::ember()
}

pub(super) fn builtin(
    id: Agent,
    name: &str,
    role: &str,
    avatar: &str,
    locale: Locale,
) -> AgentProfile {
    let extra_instructions = default_instructions(&id, locale).to_string();
    AgentProfile {
        id,
        name: name.to_string(),
        role: role.to_string(),
        role_id: None,
        avatar: avatar.to_string(),
        cli: String::new(),
        model: String::new(),
        model_tier: None,
        reasoning_effort: None,
        follow_default_llm: true,
        fallback: Vec::new(),
        command: String::new(),
        builtin: true,
        extra_instructions,
        title: None,
        description: None,
        chat_color: None,
        extra_dirs: Vec::new(),
        notification_mode: None,
        backup_mode: None,
    }
}

pub(super) fn builtins(locale: Locale) -> Vec<AgentProfile> {
    let ember = AgentProfile {
        title: Some(i18n::text(locale, "agents.catalog.ember.title").to_string()),
        description: Some(i18n::text(locale, "agents.catalog.ember.description").to_string()),
        ..builtin(
            Agent::ember(),
            "Ember",
            i18n::text(locale, "agents.catalog.ember.role"),
            "ember",
            locale,
        )
    };
    let advisor = AgentProfile {
        model_tier: Some(ModelTier::Basic),
        title: Some(i18n::text(locale, "agents.catalog.advisor.title").to_string()),
        description: Some(i18n::text(locale, "agents.catalog.advisor.description").to_string()),
        ..builtin(
            Agent::advisor(),
            "Advisor",
            i18n::text(locale, "agents.catalog.advisor.role"),
            ADVISOR,
            locale,
        )
    };
    vec![ember, advisor]
}

pub(super) fn initial_agents(locale: Locale) -> Vec<AgentProfile> {
    INITIAL_AGENTS
        .iter()
        .map(|(name, role_key, avatar)| AgentProfile {
            id: Agent(name_key(name)),
            name: name.to_string(),
            role: i18n::text(locale, role_key).to_string(),
            role_id: None,
            avatar: avatar.to_string(),
            cli: String::new(),
            model: String::new(),
            model_tier: None,
            reasoning_effort: None,
            follow_default_llm: true,
            fallback: Vec::new(),
            command: String::new(),
            builtin: false,
            extra_instructions: String::new(),
            title: None,
            description: None,
            chat_color: None,
            extra_dirs: Vec::new(),
            notification_mode: None,
            backup_mode: None,
        })
        .collect()
}
