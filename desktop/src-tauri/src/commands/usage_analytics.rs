use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::{CardUsageSummary, DbState, UsageAnalyticsQuery, UsageAnalyticsResponse};

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GetUsageAnalyticsArgs {
    #[serde(default)]
    pub days: Option<u32>,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub project_id: Option<i64>,
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub provider_id: Option<String>,
}

impl From<GetUsageAnalyticsArgs> for UsageAnalyticsQuery {
    fn from(args: GetUsageAnalyticsArgs) -> Self {
        Self {
            days: args.days,
            from: args.from,
            to: args.to,
            timezone: args.timezone,
            project_id: args.project_id,
            agent_id: args.agent_id,
            provider_id: args.provider_id,
        }
    }
}

pub(crate) fn get_usage_analytics_exec(
    app: &AppHandle,
    args: GetUsageAnalyticsArgs,
) -> Result<UsageAnalyticsResponse, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let query = UsageAnalyticsQuery::from(args);
    db.query_usage_analytics(&query)
        .map_err(|error| error.to_string())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn get_usage_analytics(
    app: AppHandle,
    days: Option<u32>,
    from: Option<String>,
    to: Option<String>,
    timezone: Option<String>,
    project_id: Option<i64>,
    agent_id: Option<String>,
    provider_id: Option<String>,
) -> Result<UsageAnalyticsResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        get_usage_analytics_exec(
            &app,
            GetUsageAnalyticsArgs {
                days,
                from,
                to,
                timezone,
                project_id,
                agent_id,
                provider_id,
            },
        )
    })
    .await
    .map_err(|error| format!("Falha interna ao consultar uso: {error}"))?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CardUsageArgs {
    pub project_id: i64,
    pub item_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetCardBudgetAndModelArgs {
    pub project_id: i64,
    pub item_id: String,
    #[serde(default)]
    pub budget_usd: Option<f64>,
    #[serde(default)]
    pub preferred_provider: Option<String>,
    #[serde(default)]
    pub preferred_model: Option<String>,
}

#[tauri::command]
pub fn get_card_usage_summary(
    app: AppHandle,
    args: CardUsageArgs,
) -> Result<CardUsageSummary, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.get_card_usage_summary(args.project_id, &args.item_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn set_card_budget_and_model(
    app: AppHandle,
    args: SetCardBudgetAndModelArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.set_card_budget_and_model(
        args.project_id,
        &args.item_id,
        args.budget_usd,
        args.preferred_provider.as_deref(),
        args.preferred_model.as_deref(),
    )
    .map_err(|error| error.to_string())
}
