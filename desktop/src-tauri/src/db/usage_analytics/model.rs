use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageAnalyticsQuery {
    pub days: Option<u32>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub timezone: Option<String>,
    pub project_id: Option<i64>,
    pub agent_id: Option<String>,
    pub provider_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRange {
    pub from: String,
    pub to: String,
    pub days: u32,
    pub timezone: String,
    pub offset: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotals {
    pub turns: u64,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
    pub total_tokens: u64,
    pub cost_usd_estimated: Option<f64>,
    pub priced_turns: u64,
    pub unpriced_turns: u64,
    pub fallback_turns: u64,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSavings {
    pub cache_savings_usd: f64,
    pub light_tier_savings_usd: f64,
    pub total_savings_usd: f64,
    pub savings_percent: f64,
    pub cache_hit_percent: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyProviderUsage {
    pub date: String,
    pub provider_id: String,
    pub turns: u64,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
    pub total_tokens: u64,
    pub cost_usd_estimated: Option<f64>,
    pub unpriced_turns: u64,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyUsage {
    pub date: String,
    pub turns: u64,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
    pub total_tokens: u64,
    pub cost_usd_estimated: Option<f64>,
    pub unpriced_turns: u64,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderBreakdown {
    pub provider_id: String,
    pub turns: u64,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
    pub total_tokens: u64,
    pub cost_usd_estimated: Option<f64>,
    pub unpriced_turns: u64,
    pub fallback_turns: u64,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentBreakdown {
    pub agent_id: String,
    pub turns: u64,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
    pub total_tokens: u64,
    pub cost_usd_estimated: Option<f64>,
    pub unpriced_turns: u64,
    pub fallback_turns: u64,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelBreakdown {
    pub provider_id: String,
    pub model: String,
    pub turns: u64,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
    pub total_tokens: u64,
    pub cost_usd_estimated: Option<f64>,
    pub unpriced_turns: u64,
    pub price_basis: Option<String>,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskBreakdown {
    pub card_id: String,
    pub project_id: Option<i64>,
    pub title: Option<String>,
    pub public_id: Option<String>,
    pub effort: Option<i64>,
    pub turns: u64,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
    pub total_tokens: u64,
    pub cost_usd_estimated: Option<f64>,
    pub unpriced_turns: u64,
    pub duration_ms: u64,
    pub tokens_per_sec: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageAnalyticsResponse {
    pub range: UsageRange,
    pub totals: UsageTotals,
    pub savings: UsageSavings,
    pub daily_by_provider: Vec<DailyProviderUsage>,
    pub daily: Vec<DailyUsage>,
    pub by_provider: Vec<ProviderBreakdown>,
    pub by_agent: Vec<AgentBreakdown>,
    pub by_model: Vec<ModelBreakdown>,
    pub by_task: Vec<TaskBreakdown>,
    pub pricing_version: String,
    pub cost_disclaimer: String,
}
