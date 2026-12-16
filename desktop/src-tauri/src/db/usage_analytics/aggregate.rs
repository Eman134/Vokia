use std::collections::BTreeMap;

use super::super::usage_pricing::estimate_usage_price;
use super::bucket::{round_percent, round_usd, Bucket, StoredUsageRow};
use super::model::{
    AgentBreakdown, DailyProviderUsage, DailyUsage, ModelBreakdown, ProviderBreakdown, TaskBreakdown, UsageSavings,
    UsageTotals,
};

const MS_PER_SEC: f64 = 1000.0;
const RATE_PRECISION: f64 = 10.0;

#[derive(Default)]
struct TaskEntry {
    project_id: Option<i64>,
    title: Option<String>,
    public_id: Option<String>,
    effort: Option<i64>,
    bucket: Bucket,
}

impl TaskEntry {
    // A primeira linha que trouxer cada dado do card preenche o que faltava.
    fn add(&mut self, row: &StoredUsageRow) {
        self.project_id = self.project_id.or(row.project_id);
        self.title = self.title.take().or_else(|| row.card_title.clone());
        self.public_id = self.public_id.take().or_else(|| row.card_public_id.clone());
        self.effort = self.effort.or(row.card_effort);
        self.bucket.add(row);
    }

    fn into_breakdown(self, card_id: String) -> TaskBreakdown {
        let bucket = self.bucket;
        let total_tokens = bucket.total_tokens();
        let tokens_per_sec = (bucket.duration_ms > 0).then(|| {
            let rate = total_tokens as f64 / (bucket.duration_ms as f64 / MS_PER_SEC);
            (rate * RATE_PRECISION).round() / RATE_PRECISION
        });
        TaskBreakdown {
            card_id,
            project_id: self.project_id,
            title: self.title,
            public_id: self.public_id,
            effort: self.effort,
            turns: bucket.turns,
            input_tokens: bucket.input_tokens,
            cached_input_tokens: bucket.cached_input_tokens,
            cache_write_tokens: bucket.cache_write_tokens,
            output_tokens: bucket.output_tokens,
            thought_tokens: bucket.thought_tokens,
            total_tokens,
            cost_usd_estimated: bucket.cost_usd_estimated(),
            unpriced_turns: bucket.unpriced_turns,
            duration_ms: bucket.duration_ms,
            tokens_per_sec,
        }
    }
}

#[derive(Default)]
pub(super) struct UsageAggregation {
    total: Bucket,
    daily_by_provider: BTreeMap<(String, String), Bucket>,
    daily: BTreeMap<String, Bucket>,
    providers: BTreeMap<String, Bucket>,
    agents: BTreeMap<String, Bucket>,
    models: BTreeMap<(String, String), Bucket>,
    tasks: BTreeMap<String, TaskEntry>,
    cache_savings_usd: f64,
    light_tier_savings_usd: f64,
}

pub(super) struct AggregatedUsage {
    pub(super) totals: UsageTotals,
    pub(super) savings: UsageSavings,
    pub(super) daily_by_provider: Vec<DailyProviderUsage>,
    pub(super) daily: Vec<DailyUsage>,
    pub(super) by_provider: Vec<ProviderBreakdown>,
    pub(super) by_agent: Vec<AgentBreakdown>,
    pub(super) by_model: Vec<ModelBreakdown>,
    pub(super) by_task: Vec<TaskBreakdown>,
}

impl UsageAggregation {
    // Réplicas (`agente-2`) somam no agente base.
    pub(super) fn add(&mut self, row: &StoredUsageRow, day: String) {
        self.total.add(row);
        self.daily_by_provider.entry((day.clone(), row.provider_id.clone())).or_default().add(row);
        self.daily.entry(day).or_default().add(row);
        self.providers.entry(row.provider_id.clone()).or_default().add(row);
        let base_agent = crate::agents::replica_of(&row.agent_id).map_or(row.agent_id.as_str(), |(base, _)| base);
        self.agents.entry(base_agent.to_string()).or_default().add(row);
        self.models.entry((row.provider_id.clone(), row.model.clone())).or_default().add(row);
        if let Some(card_id) = row.card_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            self.tasks.entry(card_id.to_string()).or_default().add(row);
        }
        if let Some(estimate) = estimate_usage_price(&row.model, row.token_counts()) {
            self.cache_savings_usd += estimate.cache_savings_usd;
            self.light_tier_savings_usd += estimate.light_tier_savings_usd;
        }
    }

    // A economia é medida contra o custo que se teria pago sem cache nem modelo leve.
    fn savings(&self) -> UsageSavings {
        let total_savings_usd = self.cache_savings_usd + self.light_tier_savings_usd;
        let without_savings = self.total.cost_sum + total_savings_usd;
        let savings_percent =
            if without_savings > 0.0 { round_percent(total_savings_usd / without_savings * 100.0) } else { 0.0 };
        UsageSavings {
            cache_savings_usd: round_usd(self.cache_savings_usd),
            light_tier_savings_usd: round_usd(self.light_tier_savings_usd),
            total_savings_usd: round_usd(total_savings_usd),
            savings_percent,
            cache_hit_percent: self.total.cache_hit_percent(),
        }
    }

    pub(super) fn finish(self) -> AggregatedUsage {
        let savings = self.savings();
        let totals = self.total.totals();
        let daily_by_provider =
            self.daily_by_provider.into_iter().map(|((date, provider), b)| b.into_daily_provider(date, provider)).collect();
        let daily = self.daily.into_iter().map(|(date, b)| b.into_daily(date)).collect();

        let mut by_provider: Vec<ProviderBreakdown> =
            self.providers.into_iter().map(|(id, b)| b.into_provider(id)).collect();
        by_provider.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens).then_with(|| a.provider_id.cmp(&b.provider_id)));

        let mut by_agent: Vec<AgentBreakdown> = self.agents.into_iter().map(|(id, b)| b.into_agent(id)).collect();
        by_agent.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens).then_with(|| a.agent_id.cmp(&b.agent_id)));

        let mut by_model: Vec<ModelBreakdown> =
            self.models.into_iter().map(|((provider, model), b)| b.into_model(provider, model)).collect();
        by_model.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens).then_with(|| a.model.cmp(&b.model)));

        let mut by_task: Vec<TaskBreakdown> =
            self.tasks.into_iter().map(|(card_id, entry)| entry.into_breakdown(card_id)).collect();
        by_task.sort_by(|a, b| {
            b.total_tokens
                .cmp(&a.total_tokens)
                .then_with(|| b.duration_ms.cmp(&a.duration_ms))
                .then_with(|| a.card_id.cmp(&b.card_id))
        });

        AggregatedUsage { totals, savings, daily_by_provider, daily, by_provider, by_agent, by_model, by_task }
    }
}
