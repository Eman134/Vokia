use tauri::{AppHandle, Emitter, Manager};

use crate::agents::AgentRegistry;
use crate::db::{DbState, SETTING_ACTIVE_LLM};
use crate::orchestrator::fallback::{
    load_global_active_llm, resolve_model_for_provider, LlmTarget,
};
use crate::providers::{
    validate_reasoning_effort, ProviderConfig, ProviderRegistry,
};
use crate::state::AppState;

use super::args::{ProviderIdArgs, SaveProviderArgs, SetActiveLlmArgs, SetProviderEnabledArgs};
use super::process::split_command;

pub(crate) fn get_active_llm_exec(app: &AppHandle) -> Result<Option<LlmTarget>, String> {
    Ok(load_global_active_llm(app))
}

pub(crate) async fn set_active_llm_exec(
    app: &AppHandle,
    args: SetActiveLlmArgs,
) -> Result<LlmTarget, String> {
    let cli = args.cli.trim().to_string();
    if cli.is_empty() {
        return Err(crate::i18n::text(crate::i18n::locale_from_app(app), "providers.cliIdRequired").to_string());
    }
    let provider = app
        .state::<ProviderRegistry>()
        .get(&cli)
        .map_err(|error| error.to_string())?;
    if !provider.enabled {
        let locale = crate::i18n::locale_from_app(app);
        let reason = provider
            .disabled_reason
            .as_deref()
            .unwrap_or_else(|| crate::i18n::text(locale, "providers.disabledDefaultReason"));
        return Err(crate::i18n::format(
            locale,
            "providers.disabled",
            &[("label", &provider.label), ("reason", reason)],
        ));
    }
    let normalized_effort = validate_reasoning_effort(args.reasoning_effort.as_deref())?;
    let resolved_model = match args.model.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
        Some(explicit) => Some(provider.resolve_model_with_effort(explicit, normalized_effort.as_deref())),
        None if args.model_tier.is_some() => None,
        None => {
            let fallback_model = resolve_model_for_provider(&provider, None, "");
            Some(provider.resolve_model_with_effort(&fallback_model, normalized_effort.as_deref()))
        }
    };
    let target = LlmTarget {
        cli,
        model_tier: args.model_tier,
        model: resolved_model,
        reasoning_effort: normalized_effort,
    };
    let serialized = serde_json::to_string(&target).map_err(|error| error.to_string())?;
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    db.save_setting(SETTING_ACTIVE_LLM, &serialized)
        .map_err(|error| error.to_string())?;

    if let Ok(team) = app.state::<AgentRegistry>().team() {
        let state = app.state::<AppState>();
        for profile in team.profiles() {
            if profile.follow_default_llm {
                state.sessions.retire_agent(&profile.id).await;
            }
        }
    }
    let _ = app.emit(
        crate::events::EVENT_NAME,
        crate::events::VokiaEvent::ProvidersChanged,
    );
    Ok(target)
}

pub(crate) async fn save_provider_exec(
    app: &AppHandle,
    args: SaveProviderArgs,
) -> Result<ProviderConfig, String> {
    let locale = crate::i18n::locale_from_app(app);
    let mut config = args.config;
    validate_provider_config(locale, &config)?;
    config.tier_efforts = config.tier_efforts.validated()?;
    let registry = app.state::<ProviderRegistry>();
    let efforts_changed = registry
        .get(&config.id)
        .is_ok_and(|current| current.tier_efforts != config.tier_efforts);
    let saved = registry
        .save_provider(config)
        .map_err(|error| error.to_string())?;
    if efforts_changed {
        retire_team_sessions(app).await;
    }
    if let Some(state) = app.try_state::<AppState>() {
        state.usage.invalidate_provider(&saved.id);
    }
    let _ = app.emit(
        crate::events::EVENT_NAME,
        crate::events::VokiaEvent::ProvidersChanged,
    );
    Ok(saved)
}

// O esforço é argumento de abertura da CLI: sessão já aberta seguiria com o antigo.
async fn retire_team_sessions(app: &AppHandle) {
    let (Some(state), Ok(team)) = (app.try_state::<AppState>(), app.state::<AgentRegistry>().team()) else {
        return;
    };
    for profile in team.profiles() {
        state.sessions.retire_agent(&profile.id).await;
    }
}

pub(crate) fn set_provider_enabled_exec(
    app: &AppHandle,
    args: SetProviderEnabledArgs,
) -> Result<ProviderConfig, String> {
    let updated = app
        .state::<ProviderRegistry>()
        .set_enabled(&args.id, args.enabled, args.reason.as_deref())
        .map_err(|error| error.to_string())?;
    if let Some(state) = app.try_state::<AppState>() {
        state.usage.invalidate_provider(&updated.id);
    }
    let _ = app.emit(
        crate::events::EVENT_NAME,
        crate::events::VokiaEvent::ProvidersChanged,
    );
    Ok(updated)
}

pub(crate) fn delete_provider_exec(app: &AppHandle, args: ProviderIdArgs) -> Result<(), String> {
    let locale = crate::i18n::locale_from_app(app);
    delete_provider_impl(
        locale,
        &app.state::<ProviderRegistry>(),
        &app.state::<AgentRegistry>(),
        &args.id,
    )?;
    if let Some(state) = app.try_state::<AppState>() {
        state.usage.remove_provider(&args.id);
    }
    Ok(())
}

pub(super) fn delete_provider_impl(
    locale: crate::i18n::Locale,
    providers: &ProviderRegistry,
    agents: &AgentRegistry,
    id: &str,
) -> Result<(), String> {
    let team = agents.team().map_err(|error| error.to_string())?;
    if let Some(in_use) = team.profiles().iter().find(|agent| agent.uses_provider(id)) {
        return Err(crate::i18n::format(
            locale,
            "providers.inUseByAgent",
            &[("id", id), ("agent", &in_use.name)],
        ));
    }
    providers
        .remove_provider(id)
        .map_err(|error| error.to_string())
}

pub(super) fn validate_provider_config(locale: crate::i18n::Locale, config: &ProviderConfig) -> Result<(), String> {
    let id = config.id.trim();
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(crate::i18n::text(locale, "providers.invalidProviderId").to_string());
    }
    if config.label.trim().is_empty() {
        return Err(crate::i18n::text(locale, "providers.labelRequired").to_string());
    }
    split_command(locale, &config.default_command)?;
    Ok(())
}
