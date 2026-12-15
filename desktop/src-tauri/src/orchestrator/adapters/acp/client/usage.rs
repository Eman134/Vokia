use serde_json::Value as Json;

use crate::claude::TurnUsage;
use crate::providers::ProviderConfig;

pub(super) fn extract_content_text(update: &Json) -> Option<String> {
    if let Some(s) = update.pointer("/content/text").and_then(Json::as_str) {
        return Some(s.to_string());
    }
    if let Some(s) = update.get("text").and_then(Json::as_str) {
        return Some(s.to_string());
    }
    None
}

pub(super) fn extract_usage_from_result(
    value: &Json,
    provider: Option<&ProviderConfig>,
    model: &str,
) -> Option<TurnUsage> {
    let usage = value.get("usage").unwrap_or(value);
    let input_tokens = usage
        .get("inputTokens")
        .or_else(|| usage.get("input_tokens"))
        .and_then(Json::as_u64);
    let output_tokens = usage
        .get("outputTokens")
        .or_else(|| usage.get("output_tokens"))
        .and_then(Json::as_u64);
    let cached_input_tokens = usage
        .get("cachedInputTokens")
        .or_else(|| usage.get("cachedReadTokens"))
        .or_else(|| usage.get("cache_read_input_tokens"))
        .and_then(Json::as_u64);
    let cache_write_tokens = usage
        .get("cachedWriteTokens")
        .or_else(|| usage.get("cacheWriteTokens"))
        .or_else(|| usage.get("cache_creation_input_tokens"))
        .and_then(Json::as_u64);
    let thought_tokens = usage
        .get("thoughtTokens")
        .or_else(|| usage.get("reasoning_tokens"))
        .and_then(Json::as_u64);
    let raw_cost_usd = usage
        .get("costUsd")
        .or_else(|| usage.get("total_cost_usd"))
        .and_then(Json::as_f64);

    if input_tokens.is_none()
        && output_tokens.is_none()
        && cached_input_tokens.is_none()
        && cache_write_tokens.is_none()
        && thought_tokens.is_none()
        && raw_cost_usd.is_none()
    {
        return None;
    }

    let trimmed_model = model.trim();
    let cost_usd = raw_cost_usd.or_else(|| {
        if trimmed_model.is_empty() {
            return None;
        }
        let counts = crate::db::usage_pricing::TokenCounts {
            input_tokens: input_tokens.unwrap_or(0),
            cached_input_tokens: cached_input_tokens.unwrap_or(0),
            cache_write_tokens: cache_write_tokens.unwrap_or(0),
            output_tokens: output_tokens.unwrap_or(0),
            thought_tokens: thought_tokens.unwrap_or(0),
        };
        (counts.total() > 0)
            .then(|| crate::db::usage_pricing::estimate_usage_price(trimmed_model, counts))
            .flatten()
            .map(|est| est.cost_usd)
    });

    Some(TurnUsage {
        provider: provider.map(|p| p.id.clone()),
        model: (!trimmed_model.is_empty()).then(|| trimmed_model.to_string()),
        input_tokens,
        output_tokens,
        cached_input_tokens,
        cache_write_tokens,
        thought_tokens,
        cost_usd,
        is_fallback: None,
        ..Default::default()
    })
}
