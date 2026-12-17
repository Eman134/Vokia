use crate::providers::{ModelTier, ProviderConfig, ProviderRegistry};
use crate::usage::{UsageEngine, DEFAULT_WARN_THRESHOLD};

use super::super::fallback::{resolve_model_for_provider, LlmTarget};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasicProviderCandidate {
    pub provider: ProviderConfig,
    pub model: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderSelectionResult {
    Selected(BasicProviderCandidate),
    PostponedUsageLimit,
    NoEnabledProvider,
}

/// Checks whether a provider has any non-expired usage window at or above `DEFAULT_WARN_THRESHOLD` (75%)
/// or is paused by `UsageLimitGate`. Respects active extra credits.
pub fn is_provider_at_or_above_warn_threshold(
    usage: &UsageEngine,
    provider_id: &str,
    model: Option<&str>,
    now_ms: u64,
) -> bool {
    if usage.is_provider_using_credits(provider_id) {
        return false;
    }
    if usage.is_provider_paused_by_limit(provider_id, model, now_ms) {
        return true;
    }
    let snapshot = usage.snapshot(Some(provider_id), now_ms);
    let Some(plan_usage) = snapshot.providers.into_iter().find(|p| p.provider_id == provider_id) else {
        return false;
    };
    if plan_usage.is_using_credits() {
        return false;
    }
    plan_usage.all_windows().into_iter().any(|window| {
        !window.is_expired(now_ms) && (window.rejected || window.percent >= DEFAULT_WARN_THRESHOLD)
    })
}

/// Dynamically selects any enabled, available provider in `ModelTier::Basic` that is below 75% usage
/// and not paused. Never hardcodes Claude as mandatory. `is_cooling(provider, model)` leaves out pairs
/// the CLI already refused as unavailable.
pub fn select_basic_provider_candidate(
    providers: &ProviderRegistry,
    usage: &UsageEngine,
    global_active: Option<&LlmTarget>,
    now_ms: u64,
    mut is_cooling: impl FnMut(&str, &str) -> bool,
) -> ProviderSelectionResult {
    let all = providers.list().unwrap_or_default();
    let enabled: Vec<ProviderConfig> = all.into_iter().filter(|p| p.enabled).collect();
    if enabled.is_empty() {
        return ProviderSelectionResult::NoEnabledProvider;
    }

    let mut ordered: Vec<ProviderConfig> = Vec::with_capacity(enabled.len());
    if let Some(active) = global_active {
        if let Some(pos) = enabled.iter().position(|p| p.id == active.cli) {
            ordered.push(enabled[pos].clone());
        }
    }
    for provider in enabled {
        if !ordered.iter().any(|p| p.id == provider.id) {
            ordered.push(provider);
        }
    }

    for provider in ordered {
        let model = resolve_model_for_provider(&provider, Some(ModelTier::Basic), "");
        if model.trim().is_empty() {
            continue;
        }
        if is_cooling(&provider.id, &model)
            || is_provider_at_or_above_warn_threshold(usage, &provider.id, Some(&model), now_ms)
        {
            continue;
        }
        return ProviderSelectionResult::Selected(BasicProviderCandidate { provider, model });
    }

    ProviderSelectionResult::PostponedUsageLimit
}
