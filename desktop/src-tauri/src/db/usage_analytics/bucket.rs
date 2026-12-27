use super::super::usage_pricing::{PriceQuery, TokenCounts};
use super::model::{AgentBreakdown, DailyProviderUsage, DailyUsage, ModelBreakdown, ProviderBreakdown, UsageTotals};

const USD_PRECISION: f64 = 1_000_000.0;
const PERCENT_PRECISION: f64 = 10.0;

pub(super) fn round_usd(value: f64) -> f64 {
    (value * USD_PRECISION).round() / USD_PRECISION
}

pub(super) fn round_percent(value: f64) -> f64 {
    (value * PERCENT_PRECISION).round() / PERCENT_PRECISION
}

pub(super) struct StoredUsageRow {
    pub(super) occurred_at: i64,
    pub(super) project_id: Option<i64>,
    pub(super) card_id: Option<String>,
    pub(super) card_title: Option<String>,
    pub(super) card_public_id: Option<String>,
    pub(super) card_effort: Option<i64>,
    pub(super) agent_id: String,
    pub(super) provider_id: String,
    pub(super) model: String,
    pub(super) input_tokens: u64,
    pub(super) cached_input_tokens: u64,
    pub(super) cache_write_tokens: u64,
    pub(super) output_tokens: u64,
    pub(super) thought_tokens: u64,
    pub(super) cost_usd_estimated: Option<f64>,
    pub(super) price_basis: Option<String>,
    pub(super) is_fallback: bool,
    pub(super) duration_ms: u64,
}

fn non_negative(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<u64> {
    Ok(row.get::<_, i64>(idx)?.max(0) as u64)
}

impl StoredUsageRow {
    pub(super) fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            occurred_at: row.get(0)?,
            project_id: row.get(1)?,
            card_id: row.get(2)?,
            card_title: row.get(3)?,
            card_public_id: row.get(4)?,
            card_effort: row.get(5)?,
            agent_id: row.get(6)?,
            provider_id: row.get(7)?,
            model: row.get(8)?,
            input_tokens: non_negative(row, 9)?,
            cached_input_tokens: non_negative(row, 10)?,
            cache_write_tokens: non_negative(row, 11)?,
            output_tokens: non_negative(row, 12)?,
            thought_tokens: non_negative(row, 13)?,
            cost_usd_estimated: row.get(14)?,
            price_basis: row.get(15)?,
            is_fallback: row.get::<_, i64>(16)? != 0,
            duration_ms: non_negative(row, 17)?,
        })
    }

    pub(super) fn price_query(&self) -> PriceQuery<'_> {
        let tokens = TokenCounts {
            input_tokens: self.input_tokens,
            cached_input_tokens: self.cached_input_tokens,
            cache_write_tokens: self.cache_write_tokens,
            output_tokens: self.output_tokens,
            thought_tokens: self.thought_tokens,
        };
        PriceQuery { provider: &self.provider_id, model: &self.model, tokens, request_prompt_tokens: None }
    }
}

#[derive(Default)]
pub(super) struct Bucket {
    pub(super) turns: u64,
    pub(super) input_tokens: u64,
    pub(super) cached_input_tokens: u64,
    pub(super) cache_write_tokens: u64,
    pub(super) output_tokens: u64,
    pub(super) thought_tokens: u64,
    pub(super) cost_sum: f64,
    pub(super) priced_turns: u64,
    pub(super) unpriced_turns: u64,
    pub(super) fallback_turns: u64,
    pub(super) duration_ms: u64,
    pub(super) price_basis: Option<String>,
}

impl Bucket {
    pub(super) fn add(&mut self, row: &StoredUsageRow) {
        self.turns = self.turns.saturating_add(1);
        self.input_tokens = self.input_tokens.saturating_add(row.input_tokens);
        self.cached_input_tokens = self.cached_input_tokens.saturating_add(row.cached_input_tokens);
        self.cache_write_tokens = self.cache_write_tokens.saturating_add(row.cache_write_tokens);
        self.output_tokens = self.output_tokens.saturating_add(row.output_tokens);
        self.thought_tokens = self.thought_tokens.saturating_add(row.thought_tokens);
        self.duration_ms = self.duration_ms.saturating_add(row.duration_ms);
        if row.is_fallback {
            self.fallback_turns = self.fallback_turns.saturating_add(1);
        }
        match row.cost_usd_estimated {
            Some(cost) if cost.is_finite() => {
                self.cost_sum += cost;
                self.priced_turns = self.priced_turns.saturating_add(1);
            }
            _ => self.unpriced_turns = self.unpriced_turns.saturating_add(1),
        }
        if self.price_basis.is_none() {
            self.price_basis = row.price_basis.clone();
        }
    }

    pub(super) fn total_tokens(&self) -> u64 {
        self.input_tokens
            .saturating_add(self.cached_input_tokens)
            .saturating_add(self.cache_write_tokens)
            .saturating_add(self.output_tokens)
            .saturating_add(self.thought_tokens)
    }

    pub(super) fn cost_usd_estimated(&self) -> Option<f64> {
        (self.priced_turns > 0).then_some(round_usd(self.cost_sum))
    }

    // Parcela do contexto de entrada servida pelo cache.
    pub(super) fn cache_hit_percent(&self) -> f64 {
        let input_context =
            self.input_tokens.saturating_add(self.cached_input_tokens).saturating_add(self.cache_write_tokens);
        if input_context == 0 {
            return 0.0;
        }
        round_percent(self.cached_input_tokens as f64 / input_context as f64 * 100.0)
    }

    pub(super) fn totals(&self) -> UsageTotals {
        UsageTotals {
            turns: self.turns,
            input_tokens: self.input_tokens,
            cached_input_tokens: self.cached_input_tokens,
            cache_write_tokens: self.cache_write_tokens,
            output_tokens: self.output_tokens,
            thought_tokens: self.thought_tokens,
            total_tokens: self.total_tokens(),
            cost_usd_estimated: self.cost_usd_estimated(),
            priced_turns: self.priced_turns,
            unpriced_turns: self.unpriced_turns,
            fallback_turns: self.fallback_turns,
            duration_ms: self.duration_ms,
        }
    }

    pub(super) fn into_daily_provider(self, date: String, provider_id: String) -> DailyProviderUsage {
        DailyProviderUsage {
            date,
            provider_id,
            turns: self.turns,
            input_tokens: self.input_tokens,
            cached_input_tokens: self.cached_input_tokens,
            cache_write_tokens: self.cache_write_tokens,
            output_tokens: self.output_tokens,
            thought_tokens: self.thought_tokens,
            total_tokens: self.total_tokens(),
            cost_usd_estimated: self.cost_usd_estimated(),
            unpriced_turns: self.unpriced_turns,
            duration_ms: self.duration_ms,
        }
    }

    pub(super) fn into_daily(self, date: String) -> DailyUsage {
        DailyUsage {
            date,
            turns: self.turns,
            input_tokens: self.input_tokens,
            cached_input_tokens: self.cached_input_tokens,
            cache_write_tokens: self.cache_write_tokens,
            output_tokens: self.output_tokens,
            thought_tokens: self.thought_tokens,
            total_tokens: self.total_tokens(),
            cost_usd_estimated: self.cost_usd_estimated(),
            unpriced_turns: self.unpriced_turns,
            duration_ms: self.duration_ms,
        }
    }

    pub(super) fn into_provider(self, provider_id: String) -> ProviderBreakdown {
        ProviderBreakdown {
            provider_id,
            turns: self.turns,
            input_tokens: self.input_tokens,
            cached_input_tokens: self.cached_input_tokens,
            cache_write_tokens: self.cache_write_tokens,
            output_tokens: self.output_tokens,
            thought_tokens: self.thought_tokens,
            total_tokens: self.total_tokens(),
            cost_usd_estimated: self.cost_usd_estimated(),
            unpriced_turns: self.unpriced_turns,
            fallback_turns: self.fallback_turns,
            duration_ms: self.duration_ms,
        }
    }

    pub(super) fn into_agent(self, agent_id: String) -> AgentBreakdown {
        AgentBreakdown {
            agent_id,
            turns: self.turns,
            input_tokens: self.input_tokens,
            cached_input_tokens: self.cached_input_tokens,
            cache_write_tokens: self.cache_write_tokens,
            output_tokens: self.output_tokens,
            thought_tokens: self.thought_tokens,
            total_tokens: self.total_tokens(),
            cost_usd_estimated: self.cost_usd_estimated(),
            unpriced_turns: self.unpriced_turns,
            fallback_turns: self.fallback_turns,
            duration_ms: self.duration_ms,
        }
    }

    pub(super) fn into_model(self, provider_id: String, model: String) -> ModelBreakdown {
        ModelBreakdown {
            provider_id,
            model,
            turns: self.turns,
            input_tokens: self.input_tokens,
            cached_input_tokens: self.cached_input_tokens,
            cache_write_tokens: self.cache_write_tokens,
            output_tokens: self.output_tokens,
            thought_tokens: self.thought_tokens,
            total_tokens: self.total_tokens(),
            cost_usd_estimated: self.cost_usd_estimated(),
            unpriced_turns: self.unpriced_turns,
            duration_ms: self.duration_ms,
            price_basis: self.price_basis,
        }
    }
}
