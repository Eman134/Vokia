use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::claude::TurnUsage;
use crate::db::{DbState, NewUsageRecord, UsageOutcome};
use crate::providers::ProviderConfig;

use super::emit::now_millis;
use super::fallback::{resolve_model_for_provider, LlmTarget};

const THREAD_USAGE_ORIGIN: &str = "quick";

// Agente sem modelo próprio herda o provedor global; sem isto a CLI recebia `--model ""` e usava o padrão da conta.
pub(super) fn thread_model(provider: &ProviderConfig, own: Option<&str>, global: Option<&LlmTarget>) -> String {
    let own = own.unwrap_or_default().trim();
    let inherited = global.filter(|target| own.is_empty() && target.cli == provider.id);
    match inherited {
        Some(target) => resolve_model_for_provider(provider, target.model_tier, target.model.as_deref().unwrap_or_default()),
        None => resolve_model_for_provider(provider, None, own),
    }
}

pub(super) fn record_thread_usage(app: &AppHandle, project_id: Option<i64>, agent: &Agent, usage: &mut TurnUsage, duration_ms: u64, outcome: UsageOutcome) {
    let Ok(occurred_at) = now_millis() else {
        return;
    };
    let record = NewUsageRecord::from_turn_usage(
        occurred_at as i64,
        project_id,
        None,
        agent.as_str(),
        THREAD_USAGE_ORIGIN,
        usage,
        duration_ms,
    )
    .with_outcome(outcome);
    if usage.cost_usd.is_none() {
        usage.cost_usd = record.cost_usd_estimated;
    }
    if let Some(db) = app.state::<DbState>().db() {
        db.flag_heavy_turn(usage);
        let _ = db.record_usage(&record);
    }
}

#[cfg(test)]
#[path = "../../tests/ephemeral_llm_tests.rs"]
mod tests;
