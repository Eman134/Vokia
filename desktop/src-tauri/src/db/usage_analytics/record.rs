use crate::claude::TurnUsage;

use super::super::connection::Db;
use super::super::error::DbError;
use super::super::usage_pricing::{PriceQuery, TokenCounts};
use super::range::UsageQueryError;
use super::VALID_ORIGINS;

const PROVIDER_REPORTED_BASIS: &str = "provider-reported";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsageOutcome {
    #[default]
    Ok,
    Failed,
    Stopped,
}

impl UsageOutcome {
    pub fn of_failure(stopped: bool) -> Self {
        if stopped { Self::Stopped } else { Self::Failed }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
        }
    }
}

#[derive(Clone, Debug)]
pub struct NewUsageRecord {
    pub occurred_at: i64,
    pub project_id: Option<i64>,
    pub card_id: Option<String>,
    pub agent_id: String,
    pub provider_id: String,
    pub model: String,
    pub origin: String,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
    pub cost_usd_estimated: Option<f64>,
    pub price_basis: Option<String>,
    pub is_fallback: bool,
    pub duration_ms: u64,
    pub prompt_id: Option<String>,
    pub outcome: UsageOutcome,
    pub api_calls: Option<u64>,
    pub tool_output_bytes: Option<u64>,
}

impl NewUsageRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn from_turn_usage(
        occurred_at: i64,
        project_id: Option<i64>,
        card_id: Option<String>,
        agent_id: impl Into<String>,
        origin: impl Into<String>,
        usage: &TurnUsage,
        duration_ms: u64,
    ) -> Self {
        let provider_id = usage
            .provider
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("unknown")
            .to_string();
        let model = usage
            .model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("unknown")
            .to_string();
        let input_tokens = usage.input_tokens.unwrap_or(0);
        let cached_input_tokens = usage.cached_input_tokens.unwrap_or(0);
        let cache_write_tokens = usage.cache_write_tokens.unwrap_or(0);
        let output_tokens = usage.output_tokens.unwrap_or(0);
        let thought_tokens = usage.thought_tokens.unwrap_or(0);
        let counts = TokenCounts {
            input_tokens,
            cached_input_tokens,
            cache_write_tokens,
            output_tokens,
            thought_tokens,
        };
        let (cost_usd_estimated, price_basis) = match usage.cost_usd.filter(|cost| cost.is_finite() && *cost > 0.0) {
            Some(reported) => (Some(reported), Some(PROVIDER_REPORTED_BASIS.to_string())),
            None => PriceQuery {
                provider: &provider_id,
                model: &model,
                tokens: counts,
                request_prompt_tokens: usage.context_tokens,
            }
            .estimate()
            .map(|estimate| (estimate.cost_usd, estimate.price_basis))
            .unzip(),
        };
        let origin_raw = origin.into();
        let origin = if VALID_ORIGINS.contains(&origin_raw.as_str()) {
            origin_raw
        } else {
            "quick".to_string()
        };
        Self {
            occurred_at,
            project_id,
            card_id,
            agent_id: agent_id.into(),
            provider_id,
            model,
            origin,
            input_tokens,
            cached_input_tokens,
            cache_write_tokens,
            output_tokens,
            thought_tokens,
            cost_usd_estimated,
            price_basis,
            is_fallback: usage.is_fallback.unwrap_or(false),
            duration_ms,
            prompt_id: None,
            outcome: UsageOutcome::Ok,
            api_calls: usage.api_calls,
            tool_output_bytes: usage.tool_output_bytes,
        }
    }

    pub fn with_outcome(self, outcome: UsageOutcome) -> Self {
        Self { outcome, ..self }
    }
}

// Delta entre dois checkpoints cumulativos da sessão, para não contar o mesmo token duas vezes.
#[cfg(test)]
pub fn diff_cumulative_usage(previous: TokenCounts, current: TokenCounts) -> TokenCounts {
    TokenCounts {
        input_tokens: current.input_tokens.saturating_sub(previous.input_tokens),
        cached_input_tokens: current
            .cached_input_tokens
            .saturating_sub(previous.cached_input_tokens),
        cache_write_tokens: current
            .cache_write_tokens
            .saturating_sub(previous.cache_write_tokens),
        output_tokens: current.output_tokens.saturating_sub(previous.output_tokens),
        thought_tokens: current
            .thought_tokens
            .saturating_sub(previous.thought_tokens),
    }
}

impl Db {
    pub fn flag_heavy_turn(&self, usage: &mut TurnUsage) {
        let limit = self.turn_usage_alert().ok().flatten();
        usage.over_limit = limit.filter(|limit| usage.total_tokens() > *limit);
    }

    pub fn record_usage(&self, record: &NewUsageRecord) -> Result<(), DbError> {
        let origin = record.origin.trim();
        if !VALID_ORIGINS.contains(&origin) {
            return Err(UsageQueryError::InvalidOrigin(origin.to_string()).into());
        }
        let cost = record
            .cost_usd_estimated
            .filter(|value| value.is_finite() && *value >= 0.0);
        let conn = self.conn()?;
        let insert = if record.prompt_id.is_some() { "INSERT OR IGNORE" } else { "INSERT" };
        let sql = format!(
            "{insert} INTO usage_records (
                occurred_at, project_id, card_id, agent_id, provider_id, model, origin,
                input_tokens, cached_input_tokens, cache_write_tokens, output_tokens, thought_tokens,
                cost_usd_estimated, price_basis, is_fallback, duration_ms, prompt_id,
                outcome, api_calls, tool_output_bytes
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)"
        );
        conn.execute(
            &sql,
            rusqlite::params![
                record.occurred_at,
                record.project_id,
                record.card_id,
                record.agent_id,
                record.provider_id,
                record.model,
                origin,
                record.input_tokens as i64,
                record.cached_input_tokens as i64,
                record.cache_write_tokens as i64,
                record.output_tokens as i64,
                record.thought_tokens as i64,
                cost,
                record.price_basis,
                i64::from(record.is_fallback),
                record.duration_ms as i64,
                record.prompt_id,
                record.outcome.as_str(),
                record.api_calls.map(|calls| calls as i64),
                record.tool_output_bytes.map(|bytes| bytes as i64),
            ],
        )?;
        Ok(())
    }
}
