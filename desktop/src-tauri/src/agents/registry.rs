use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::i18n::Locale;
use crate::providers::{ModelTier, ProviderRegistry};

use super::catalog::{builtins, initial_tier};
use super::error::AgentError;
use super::model::{Agent, AgentDraft, AgentProfile, BuiltinOverride, TeamListing};
use super::naming::{allocate_agent_id, name_key};
use super::loading::load_or_recover;
use super::storage::{AGENTS_FILE, write_file};
use super::team::{BuiltinOverrides, Team, team_of, with_instructions};
use super::validation::{own_economy_model, own_provider, require_tier, validate};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentsFile {
    pub(super) version: u32,
    pub(super) agents: Vec<AgentProfile>,
    #[serde(default)]
    pub(super) instructions: BTreeMap<String, String>,
    #[serde(default)]
    pub(super) roster_migrated: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) builtin_overrides: BuiltinOverrides,
    // Formato antigo, só do Ember: lido na carga e regravado em `builtin_overrides`.
    #[serde(default, skip_serializing)]
    pub(super) ember_override: Option<BuiltinOverride>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(super) next_id: u64,
}

pub(super) fn is_zero(value: &u64) -> bool {
    *value == 0
}

// Agentes gravados e instruções extras por id (inclusive dos embutidos, que não ficam em `agents`).
#[derive(Clone, Default)]
pub(super) struct Stored {
    pub(super) agents: Vec<AgentProfile>,
    pub(super) instructions: BTreeMap<String, String>,
    pub(super) builtin_overrides: BuiltinOverrides,
    pub(super) next_id: u64,
}

pub struct AgentRegistry {
    pub(super) file: PathBuf,
    pub(super) state: Mutex<Result<Stored, String>>,
}

impl AgentRegistry {
    pub fn load(dir: &Path) -> AgentRegistry {
        let file = dir.join(AGENTS_FILE);
        let state = load_or_recover(dir, &file).map_err(|error| error.to_string());
        AgentRegistry {
            file,
            state: Mutex::new(state),
        }
    }

    pub fn team(&self) -> Result<Team, AgentError> {
        self.team_for(Locale::default())
    }

    pub fn team_for(&self, locale: Locale) -> Result<Team, AgentError> {
        match &*self.lock() {
            Ok(stored) => Ok(Team(
                team_of(&stored.agents, &stored.builtin_overrides, locale)
                    .into_iter()
                    .map(|profile| with_instructions(profile, &stored.instructions, locale))
                    .collect(),
            )),
            Err(message) => Err(AgentError::LoadFailed(message.clone())),
        }
    }

    pub fn listing(&self, providers: &ProviderRegistry) -> Result<TeamListing, AgentError> {
        self.listing_for(providers, Locale::default())
    }

    pub fn listing_for(
        &self,
        providers: &ProviderRegistry,
        locale: Locale,
    ) -> Result<TeamListing, AgentError> {
        let team = self.team_for(locale)?;
        let presets = providers
            .presets()
            .map_err(|error| AgentError::LoadFailed(error.to_string()))?;
        Ok(TeamListing {
            agents: team.profiles().to_vec(),
            presets,
        })
    }

    pub fn create(
        &self,
        draft: &AgentDraft,
        providers: &ProviderRegistry,
    ) -> Result<AgentProfile, AgentError> {
        let provider = own_provider(draft, providers)?;
        let mut state = self.lock();
        let stored = stored_mut(&mut state)?;
        let team = team_of(&stored.agents, &stored.builtin_overrides, Locale::default());
        require_tier(draft.follow_default_llm, draft.model_tier)?;
        let (id, next_id) = allocate_agent_id(&team, stored.next_id);
        let economy_model = own_economy_model(draft.economy_model.as_ref(), providers)?.map(|(target, _)| target);
        let profile = AgentProfile { economy_model, ..validate(draft, &team, &id, provider.as_ref())? };
        let mut next = stored.agents.clone();
        next.push(profile.clone());
        write_file(
            &self.file,
            &next,
            &stored.instructions,
            &stored.builtin_overrides,
            next_id,
        )
        .map_err(AgentError::SaveFailed)?;
        stored.agents = next;
        stored.next_id = next_id;
        Ok(profile)
    }

    pub fn update(
        &self,
        id: &Agent,
        draft: &AgentDraft,
        providers: &ProviderRegistry,
    ) -> Result<AgentProfile, AgentError> {
        if let Some(builtin) = builtins(Locale::default())
            .into_iter()
            .find(|profile| &profile.id == id)
        {
            return Err(AgentError::BuiltinLocked(builtin.name));
        }
        let provider = own_provider(draft, providers)?;
        let mut state = self.lock();
        let stored = stored_mut(&mut state)?;
        let index = stored
            .agents
            .iter()
            .position(|profile| &profile.id == id)
            .ok_or_else(|| AgentError::UnknownAgent(id.to_string()))?;
        require_tier(draft.follow_default_llm, draft.model_tier)?;
        let economy_model = own_economy_model(draft.economy_model.as_ref(), providers)?.map(|(target, _)| target);
        let validated = validate(
            draft,
            &team_of(&stored.agents, &stored.builtin_overrides, Locale::default()),
            id,
            provider.as_ref(),
        )?;
        let profile = AgentProfile { economy_model, ..validated };
        let mut next = stored.agents.clone();
        next[index] = profile.clone();
        write_file(
            &self.file,
            &next,
            &stored.instructions,
            &stored.builtin_overrides,
            stored.next_id,
        )
        .map_err(AgentError::SaveFailed)?;
        stored.agents = next;
        Ok(with_instructions(profile, &stored.instructions, Locale::default()))
    }

    // Agentes importados para um projeto entram no elenco global, que é o que o app lê.
    pub fn adopt(&self, profiles: Vec<AgentProfile>) -> Result<(), AgentError> {
        let mut state = self.lock();
        let stored = stored_mut(&mut state)?;
        let mut team = team_of(&stored.agents, &stored.builtin_overrides, Locale::default());
        let mut next = stored.agents.clone();
        for mut profile in profiles {
            if team.iter().any(|known| known.id == profile.id) {
                continue;
            }
            profile.name = free_name(&team, &profile.name);
            team.push(profile.clone());
            next.push(profile);
        }
        if next.len() == stored.agents.len() {
            return Ok(());
        }
        write_file(&self.file, &next, &stored.instructions, &stored.builtin_overrides, stored.next_id)
            .map_err(AgentError::SaveFailed)?;
        stored.agents = next;
        Ok(())
    }

    // Perfis gravados antes de existir `role_id` ganham o id do papel de mesmo nome.
    pub fn backfill_role_ids(&self, id_of_name: impl Fn(&str) -> Option<String>) -> Result<(), AgentError> {
        self.rewrite_roles(|profile| {
            if profile.role_id.is_some() {
                return false;
            }
            profile.role_id = id_of_name(&profile.role);
            profile.role_id.is_some()
        })
    }

    // Quem seguia o provedor principal sem nível próprio usava o nível dele: gravá-lo mantém o modelo de antes.
    pub fn backfill_tiers(&self, primary: Option<ModelTier>) -> Result<(), AgentError> {
        let mut state = self.lock();
        let stored = stored_mut(&mut state)?;
        let mut next = stored.clone();
        for profile in next.agents.iter_mut().filter(|profile| profile.follow_default_llm) {
            profile.model_tier = profile.model_tier.or(primary).or_else(|| Some(initial_tier(&profile.id)));
        }
        for choice in next.builtin_overrides.values_mut().filter(|choice| choice.follow_default_llm.unwrap_or(true)) {
            choice.model_tier = choice.model_tier.or(primary).or_else(|| Some(ModelTier::default()));
        }
        if next.agents == stored.agents && next.builtin_overrides == stored.builtin_overrides {
            return Ok(());
        }
        write_file(&self.file, &next.agents, &next.instructions, &next.builtin_overrides, next.next_id)
            .map_err(AgentError::SaveFailed)?;
        *stored = next;
        Ok(())
    }

    // O nome do papel é só exibição: ao renomeá-lo, os agentes que o usam seguem a referência pelo id.
    pub fn rename_role(&self, role_id: &str, name: &str) -> Result<(), AgentError> {
        self.rewrite_roles(|profile| {
            let changed = profile.role_id.as_deref() == Some(role_id) && profile.role != name;
            if changed {
                profile.role = name.to_string();
            }
            changed
        })
    }

    fn rewrite_roles(&self, mut edit: impl FnMut(&mut AgentProfile) -> bool) -> Result<(), AgentError> {
        let mut state = self.lock();
        let stored = stored_mut(&mut state)?;
        let mut next = stored.agents.clone();
        let changed = next.iter_mut().fold(false, |any, profile| edit(profile) || any);
        if !changed {
            return Ok(());
        }
        write_file(&self.file, &next, &stored.instructions, &stored.builtin_overrides, stored.next_id)
            .map_err(AgentError::SaveFailed)?;
        stored.agents = next;
        Ok(())
    }

    // Só tira o registro: posições e cards são tratados antes, na mesma operação do banco.
    pub fn remove(&self, id: &Agent) -> Result<(), AgentError> {
        if let Some(builtin) = builtins(Locale::default())
            .into_iter()
            .find(|profile| &profile.id == id)
        {
            return Err(AgentError::BuiltinLocked(builtin.name));
        }
        let mut state = self.lock();
        let stored = stored_mut(&mut state)?;
        let index = stored
            .agents
            .iter()
            .position(|profile| &profile.id == id)
            .ok_or_else(|| AgentError::UnknownAgent(id.to_string()))?;
        let mut agents = stored.agents.clone();
        agents.remove(index);
        let mut instructions = stored.instructions.clone();
        instructions.remove(id.as_str());
        write_file(
            &self.file,
            &agents,
            &instructions,
            &stored.builtin_overrides,
            stored.next_id,
        )
        .map_err(AgentError::SaveFailed)?;
        stored.agents = agents;
        stored.instructions = instructions;
        Ok(())
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Result<Stored, String>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn free_name(team: &[AgentProfile], name: &str) -> String {
    let taken = |candidate: &str| team.iter().any(|known| name_key(&known.name) == name_key(candidate));
    std::iter::once(name.to_string())
        .chain((2..).map(|n| format!("{name} {n}")))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| name.to_string())
}

pub(super) fn stored_mut<'a>(
    state: &'a mut MutexGuard<'_, Result<Stored, String>>,
) -> Result<&'a mut Stored, AgentError> {
    match &mut **state {
        Ok(stored) => Ok(stored),
        Err(message) => Err(AgentError::LoadFailed(message.clone())),
    }
}
