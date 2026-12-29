use std::collections::BTreeMap;

use crate::i18n::Locale;

use super::catalog::{builtins, default_instructions};
use super::model::{Agent, AgentProfile, BuiltinOverride};
use super::naming::{name_key, replica_of};

pub(super) type BuiltinOverrides = BTreeMap<String, BuiltinOverride>;

pub(super) fn team_of(
    stored: &[AgentProfile],
    overrides: &BuiltinOverrides,
    locale: Locale,
) -> Vec<AgentProfile> {
    builtins(locale)
        .into_iter()
        .map(|mut profile| {
            if let Some(override_cfg) = overrides.get(profile.id.as_str()) {
                if let Some(cli) = &override_cfg.cli {
                    profile.cli = cli.clone();
                }
                if let Some(model) = &override_cfg.model {
                    profile.model = model.clone();
                }
                profile.model_tier = override_cfg.model_tier;
                profile.reasoning_effort = override_cfg.reasoning_effort.clone();
                profile.fallback = override_cfg.fallback.clone();
                profile.economy_model = override_cfg.economy_model.clone();
                if let Some(follow) = override_cfg.follow_default_llm {
                    profile.follow_default_llm = follow;
                }
            }
            profile
        })
        .chain(stored.iter().cloned())
        .collect()
}

pub(super) fn with_instructions(
    profile: AgentProfile,
    instructions: &BTreeMap<String, String>,
    locale: Locale,
) -> AgentProfile {
    let extra_instructions = instructions
        .get(profile.id.as_str())
        .filter(|text| !text.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| default_instructions(&profile.id, locale).to_string());
    AgentProfile {
        extra_instructions,
        ..profile
    }
}

// Um agente cadastrado com um destes nomes tem precedência sobre o envio a todos.
const EVERYONE_NAMES: [&str; 2] = ["todos", "all"];

pub struct Team(pub(super) Vec<AgentProfile>);

impl Team {
    pub fn profiles(&self) -> &[AgentProfile] {
        &self.0
    }

    pub fn ids(&self) -> impl Iterator<Item = &Agent> {
        self.0.iter().map(|profile| &profile.id)
    }

    // Réplica (<base>-<n>) usa o perfil do agente base; o nome de exibição sai de instances::display_name.
    pub fn profile(&self, id: &Agent) -> Option<&AgentProfile> {
        self.0.iter().find(|profile| &profile.id == id).or_else(|| {
            let (base, _) = replica_of(id.as_str())?;
            self.0.iter().find(|profile| profile.id.as_str() == base)
        })
    }

    pub fn name_of<'a>(&'a self, id: &'a Agent) -> &'a str {
        self.profile(id)
            .map_or_else(|| id.as_str(), |profile| profile.name.as_str())
    }

    pub fn named(&self, name: &str) -> Option<Agent> {
        let trimmed = name.trim();
        let key = name_key(trimmed);
        self.0
            .iter()
            .find(|profile| name_key(&profile.name) == key)
            .or_else(|| {
                self.0
                    .iter()
                    .find(|profile| profile.id.as_str().eq_ignore_ascii_case(trimmed))
            })
            .map(|profile| profile.id.clone())
    }

    pub fn addresses_everyone(&self, name: &str) -> bool {
        let key = name_key(name.trim());
        EVERYONE_NAMES.contains(&key.as_str()) && self.named(name).is_none()
    }

    // Todos os agentes do cadastro, menos o orquestrador e o Advisor, que só responde consultas.
    pub fn everyone(&self) -> impl Iterator<Item = &Agent> {
        self.ids().filter(|agent| !agent.is_outside_map())
    }

    pub fn roster_line(&self) -> String {
        roster_text(self.0.iter())
    }

    pub fn roster_line_among(&self, ids: &[Agent]) -> String {
        roster_text(self.0.iter().filter(|profile| ids.contains(&profile.id)))
    }
}

pub(super) fn roster_text<'a>(profiles: impl Iterator<Item = &'a AgentProfile>) -> String {
    let items: Vec<String> = profiles
        .map(|profile| format!("{} ({})", profile.name, profile.role))
        .collect();
    format!("Agentes disponíveis: {}.", join_items(&items))
}

pub(crate) fn join_items(items: &[String]) -> String {
    match items.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} e {last}", rest.join(", ")),
    }
}
