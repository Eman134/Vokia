use crate::i18n::Locale;
use crate::orchestrator::fallback::LlmTarget;
use crate::providers::{
    validate_reasoning_effort, ModelTier,
    ProviderRegistry,
};

use super::catalog::{builtins, requires_tools};
use super::error::AgentError;
use super::model::{Agent, AgentProfile, BuiltinOverride};
use super::registry::{AgentRegistry, stored_mut};
use super::storage::write_file;
use super::team::{team_of, with_instructions};
use super::validation::{is_model_id, own_economy_model, require_tier, INSTRUCTIONS_MAX_CHARS};

impl AgentRegistry {

    pub fn update_builtin_llm(
        &self,
        id: &Agent,
        choice: BuiltinLlmChoice,
        providers: &ProviderRegistry,
    ) -> Result<AgentProfile, AgentError> {
        let builtin_name = builtins(Locale::default())
            .into_iter()
            .find(|profile| &profile.id == id)
            .map(|profile| profile.name)
            .ok_or_else(|| AgentError::UnknownAgent(id.to_string()))?;
        let reasoning_effort = validate_reasoning_effort(choice.reasoning_effort.as_deref())
            .map_err(AgentError::InvalidReasoningEffort)?;
        let (cli, model) = own_builtin_llm(id, &builtin_name, &choice, providers)?.unzip();
        let economy_model = builtin_economy_model(id, &builtin_name, choice.economy_model.as_ref(), providers)?;
        // Sem a escolha explícita, o embutido segue o provedor principal.
        require_tier(choice.follow_default_llm.unwrap_or(true), choice.model_tier)?;
        let override_cfg = BuiltinOverride {
            cli,
            model,
            model_tier: choice.model_tier,
            reasoning_effort,
            fallback: choice.fallback,
            follow_default_llm: choice.follow_default_llm,
            economy_model,
        };
        let mut state = self.lock();
        let stored = stored_mut(&mut state)?;
        let mut overrides = stored.builtin_overrides.clone();
        overrides.insert(id.to_string(), override_cfg);
        write_file(&self.file, &stored.agents, &stored.instructions, &overrides, stored.next_id)
            .map_err(AgentError::SaveFailed)?;
        stored.builtin_overrides = overrides;
        let builtin = team_of(&stored.agents, &stored.builtin_overrides, Locale::default())
            .into_iter()
            .find(|profile| &profile.id == id)
            .ok_or_else(|| AgentError::UnknownAgent(id.to_string()))?;
        Ok(with_instructions(builtin, &stored.instructions, Locale::default()))
    }

    // Texto vazio apaga as instruções; o embutido é aceito, porque o campo não altera a identidade do agente.
    pub fn set_instructions(&self, id: &Agent, text: &str) -> Result<AgentProfile, AgentError> {
        let text = text.trim();
        if text.chars().count() > INSTRUCTIONS_MAX_CHARS {
            return Err(AgentError::InstructionsTooLong);
        }
        let mut state = self.lock();
        let stored = stored_mut(&mut state)?;
        let profile = team_of(&stored.agents, &stored.builtin_overrides, Locale::default())
            .into_iter()
            .find(|profile| &profile.id == id)
            .ok_or_else(|| AgentError::UnknownAgent(id.to_string()))?;
        let mut instructions = stored.instructions.clone();
        if text.is_empty() {
            instructions.remove(id.as_str());
        } else {
            instructions.insert(id.to_string(), text.to_string());
        }
        write_file(
            &self.file,
            &stored.agents,
            &instructions,
            &stored.builtin_overrides,
            stored.next_id,
        )
        .map_err(AgentError::SaveFailed)?;
        stored.instructions = instructions;
        Ok(with_instructions(profile, &stored.instructions, Locale::default()))
    }
}

pub struct BuiltinLlmChoice {
    pub cli: Option<String>,
    pub model_tier: Option<ModelTier>,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub fallback: Vec<LlmTarget>,
    pub follow_default_llm: Option<bool>,
    pub economy_model: Option<LlmTarget>,
}

fn builtin_economy_model(
    id: &Agent,
    builtin_name: &str,
    target: Option<&LlmTarget>,
    providers: &ProviderRegistry,
) -> Result<Option<LlmTarget>, AgentError> {
    let Some((target, provider)) = own_economy_model(target, providers)? else {
        return Ok(None);
    };
    if requires_tools(id) && !provider.has_tools() {
        return Err(AgentError::BuiltinRequiresTools(builtin_name.to_string()));
    }
    Ok(Some(target))
}

// Sem provedor escolhido o embutido segue o LLM padrão do usuário; o app não escolhe um por ele.
fn own_builtin_llm(
    id: &Agent,
    builtin_name: &str,
    choice: &BuiltinLlmChoice,
    providers: &ProviderRegistry,
) -> Result<Option<(String, String)>, AgentError> {
    let Some(cli_id) = choice.cli.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return match choice.follow_default_llm {
            Some(false) => Err(AgentError::ProviderRequired),
            _ => Ok(None),
        };
    };
    let provider = providers.get(cli_id).map_err(|_| AgentError::UnknownCli(cli_id.to_string()))?;
    if requires_tools(id) && !provider.has_tools() {
        return Err(AgentError::BuiltinRequiresTools(builtin_name.to_string()));
    }
    let resolved_model = crate::orchestrator::fallback::resolve_model_for_provider(
        &provider,
        choice.model_tier,
        choice.model.as_deref().unwrap_or(""),
    );
    if !is_model_id(&resolved_model) {
        return Err(AgentError::InvalidModel(resolved_model));
    }
    Ok(Some((cli_id.to_string(), resolved_model)))
}
