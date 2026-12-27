use super::super::economy::ModelChoice;
use super::super::economy::ModelPolicy;
use super::super::error::FlowError;
use super::super::routing::StepRoute;
use super::cooldown::now_millis_u64;
use super::model::{LlmTarget, OverrideReason, ResolvedCandidate};
use super::settings::{load_global_active_llm, load_global_fallback};
use crate::agents::Agent;
use crate::agents::AgentProfile;
use crate::agents::Team;
use crate::permissions::ExecutionMode;
use crate::providers::ModelTier;
use crate::providers::ProviderConfig;
use crate::providers::ProviderRegistry;
use crate::providers::ToolTransport;
use crate::state::AppState;
use std::collections::HashSet;
use tauri::AppHandle;
use tauri::Manager;

pub(crate) fn resolve_model_for_provider(
    provider: &ProviderConfig,
    tier: Option<ModelTier>,
    explicit_model: &str,
) -> String {
    let trimmed = explicit_model.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    if let Some(tier) = tier {
        let from_tier = provider.tiers.get(tier).trim();
        if !from_tier.is_empty() {
            return from_tier.to_string();
        }
    }
    provider.default_model.clone()
}

pub fn resolve_candidates(
    agent: &Agent,
    profile: &AgentProfile,
    providers: &ProviderRegistry,
    state: &AppState,
    global_active: Option<&LlmTarget>,
    global_fallback: &[LlmTarget],
    execution_mode: Option<ExecutionMode>,
) -> Vec<ResolvedCandidate> {
    resolve_candidates_with(
        agent,
        profile,
        providers,
        state,
        global_active,
        global_fallback,
        execution_mode,
        &ModelPolicy::default(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn resolve_candidates_with(
    agent: &Agent,
    profile: &AgentProfile,
    providers: &ProviderRegistry,
    state: &AppState,
    global_active: Option<&LlmTarget>,
    global_fallback: &[LlmTarget],
    execution_mode: Option<ExecutionMode>,
    policy: &ModelPolicy,
) -> Vec<ResolvedCandidate> {
    let now_ms = now_millis_u64();
    let released = state.usage.release_expired_limits(now_ms);
    let active_override = {
        let mut overrides = state
            .temporary_overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        for ret in &released.returns {
            let should_remove = overrides.get(&ret.agent).is_some_and(|ov| {
                ov.reason == OverrideReason::UsageLimit
                    && ov.original_cli == ret.original_provider_id
            });
            if should_remove {
                overrides.remove(&ret.agent);
            }
        }
        let expired = overrides
            .get(agent)
            .and_then(|ov| ov.expires_at)
            .is_some_and(|exp| now_ms >= exp);
        if expired {
            overrides.remove(agent);
        }
        overrides.get(agent).cloned()
    };

    let mut raw_targets: Vec<(
        String,
        Option<ModelTier>,
        String,
        Option<String>,
        Option<String>,
    )> = Vec::new();

    if let Some(ov) = active_override {
        raw_targets.push((
            ov.cli,
            ov.model_tier,
            ov.model,
            ov.reasoning_effort,
            Some(ov.command),
        ));
    }

    if profile.follow_default_llm {
        if let Some(global) = global_active {
            // O nível escolhido no agente vale sobre o modelo fixo do provedor global, se o provedor tem modelo nesse nível.
            let has_model = |tier: &ModelTier| {
                providers.get(&global.cli).is_ok_and(|provider| !provider.tiers.get(*tier).trim().is_empty())
            };
            let model = match profile.model_tier.filter(has_model) {
                Some(_) => String::new(),
                None => global.model.clone().unwrap_or_default(),
            };
            let tier = profile.model_tier.or(global.model_tier);
            raw_targets.push((
                global.cli.clone(),
                tier,
                model,
                global.reasoning_effort.clone(),
                None,
            ));
        }
    }

    raw_targets.push((
        profile.cli.clone(),
        profile.model_tier,
        profile.model.clone(),
        profile.reasoning_effort.clone(),
        Some(profile.command.clone()),
    ));

    for target in &profile.fallback {
        raw_targets.push((
            target.cli.clone(),
            target.model_tier,
            target.model.clone().unwrap_or_default(),
            target.reasoning_effort.clone(),
            None,
        ));
    }
    let requested_tier = match global_active {
        Some(global) if profile.follow_default_llm => profile.model_tier.or(global.model_tier),
        _ => profile.model_tier,
    };
    for target in global_fallback {
        raw_targets.push((
            target.cli.clone(),
            target.model_tier.or_else(|| {
                target
                    .model
                    .as_deref()
                    .is_none_or(str::is_empty)
                    .then_some(requested_tier)
                    .flatten()
            }),
            target.model.clone().unwrap_or_default(),
            target.reasoning_effort.clone(),
            None,
        ));
    }

    let is_ember = agent == &Agent::ember();
    let requires_sandbox = execution_mode == Some(ExecutionMode::Bypass);
    let mut cooldowns = state.cooldowns.lock().unwrap_or_else(|e| e.into_inner());
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut result = Vec::new();

    if policy
        .route
        .as_ref()
        .is_some_and(StepRoute::prefers_free_model)
    {
        let free_targets: Vec<_> = raw_targets
            .iter()
            .filter_map(|(cli, _, _, effort, _)| {
                let provider = providers
                    .get(cli)
                    .ok()
                    .filter(|provider| provider.enabled)?;
                let model = provider.free_models.first()?.clone();
                Some((cli.clone(), None, model, effort.clone(), None))
            })
            .collect();
        raw_targets.splice(0..0, free_targets);
    }
    for (cli, tier, model_raw, reasoning_effort, custom_cmd) in raw_targets {
        let Ok(provider) = providers.get(&cli) else {
            continue;
        };
        if !provider.enabled {
            continue;
        }
        if is_ember && !provider.has_tools() {
            continue;
        }
        if requires_sandbox && !provider.supports_sandbox {
            continue;
        }
        let chosen = ModelChoice {
            tier,
            model: model_raw,
            effort: reasoning_effort,
        };
        let is_free_pick = provider.free_models.contains(&chosen.model);
        let preferred = chosen.model.clone();
        let ModelChoice {
            tier,
            model: model_raw,
            effort: reasoning_effort,
        } = if is_free_pick {
            chosen
        } else {
            let mut routed = match &policy.route {
                Some(route) => route.apply(chosen),
                None => chosen,
            };
            // Antes do teto do modo Econômico, para o padrão do nível também respeitá-lo.
            routed.effort = provider.effort_or_default(routed.effort, routed.tier, &routed.model);
            let user_chosen = policy.route.as_ref().is_some_and(|route| route.user_chosen);
            if user_chosen {
                routed
            } else {
                let explicit_tier = provider.tiers.tier_of(&routed.model);
                state
                    .economy
                    .constrain(policy.agent.as_ref(), explicit_tier, routed)
            }
        };
        // Nível sem modelo cadastrado não substitui a escolha do usuário: o padrão da CLI pode até custar mais.
        let tier_is_empty = tier.is_some_and(|tier| provider.tiers.get(tier).trim().is_empty());
        let explicit = if model_raw.trim().is_empty() && tier_is_empty { &preferred } else { &model_raw };
        let base_model = resolve_model_for_provider(&provider, tier, explicit);
        let model = provider.resolve_model_with_effort(&base_model, reasoning_effort.as_deref());
        if !seen.insert((cli.clone(), model.clone())) {
            continue;
        }
        if cooldowns.is_cooling(&cli, &model) {
            continue;
        }
        if state.usage.is_model_limited(&cli, &model, now_ms)
            && !state.usage.is_provider_using_credits(&cli)
        {
            continue;
        }
        let command = custom_cmd
            .filter(|cmd| !cmd.trim().is_empty())
            .unwrap_or_else(|| provider.default_command.clone());
        result.push(ResolvedCandidate {
            cli,
            model,
            model_tier: tier,
            reasoning_effort,
            command,
            provider,
        });
    }

    result
}

pub(crate) fn effective_tool_transport_for(
    app: &AppHandle,
    state: &AppState,
    team: &Team,
    agent: &Agent,
    execution_mode: Option<ExecutionMode>,
) -> ToolTransport {
    effective_provider_for(app, state, team, agent, execution_mode)
        .map(|provider| provider.effective_tool_transport())
        .unwrap_or_default()
}

// Provedor que atenderia o agente agora: o primeiro candidato ou, sem candidato disponível, o do perfil.
pub(crate) fn effective_provider_for(
    app: &AppHandle,
    state: &AppState,
    team: &Team,
    agent: &Agent,
    execution_mode: Option<ExecutionMode>,
) -> Option<ProviderConfig> {
    let profile = team.profile(agent)?;
    let providers = app.state::<ProviderRegistry>();
    let global_active = load_global_active_llm(app);
    let global_fallback = load_global_fallback(app);
    let candidates = resolve_candidates(
        agent,
        profile,
        &providers,
        state,
        global_active.as_ref(),
        &global_fallback,
        execution_mode,
    );
    if let Some(first) = candidates.into_iter().next() {
        return Some(first.provider);
    }
    providers.get(&profile.cli).ok()
}

// Sem provedor o app não escolhe um pelo usuário: a mensagem diz onde fazer a escolha.
pub(crate) fn no_provider_error(app: &AppHandle, agent_name: &str) -> FlowError {
    FlowError::CliUnavailable(crate::i18n::format(
        crate::i18n::locale_from_app(app),
        "orchestrator.noProvider",
        &[("agent", agent_name)],
    ))
}
