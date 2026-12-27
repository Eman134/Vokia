use super::super::emit::emit;
use super::model::{OverrideReason, TemporaryOverride, DEFAULT_COOLDOWN_SECS};
use crate::agents::Agent;
use crate::events::VokiaEvent;
use crate::state::AppState;
use crate::usage::UsageLimitReturn;
use std::collections::HashMap;
use std::time::Duration;
use std::time::Instant;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;
use tauri::AppHandle;
use tauri::Manager;

#[derive(Default)]
pub struct CooldownTracker {
    entries: HashMap<(String, String), Instant>,
}

impl CooldownTracker {
    pub fn mark(&mut self, cli: &str, model: &str, duration: Duration) {
        self.entries.insert(
            (cli.to_string(), model.to_string()),
            Instant::now() + duration,
        );
    }

    pub fn is_cooling(&mut self, cli: &str, model: &str) -> bool {
        let now = Instant::now();
        self.entries.retain(|_, until| *until > now);
        self.entries
            .get(&(cli.to_string(), model.to_string()))
            .is_some_and(|until| *until > now)
    }
}

pub(crate) fn now_millis_u64() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub fn mark_cooldown(state: &AppState, cli: &str, model: &str) {
    let mut cooldowns = state.cooldowns.lock().unwrap_or_else(|e| e.into_inner());
    cooldowns.mark(cli, model, Duration::from_secs(DEFAULT_COOLDOWN_SECS));
}

pub fn emit_overrides_changed(app: &AppHandle, state: &AppState) {
    let overrides: Vec<TemporaryOverride> = state
        .temporary_overrides
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .values()
        .cloned()
        .collect();
    let _ = emit(app, VokiaEvent::TemporaryOverridesChanged { overrides });
}

// Desvio temporário de um agente: o de limite também agenda a volta ao provedor original.
pub(crate) fn install_override(app: &AppHandle, state: &AppState, temporary: TemporaryOverride, release_at_ms: Option<u64>) {
    let back = (temporary.reason == OverrideReason::UsageLimit).then_some(release_at_ms).flatten();
    if let Some(release_at_ms) = back {
        state.usage.register_limit_return(UsageLimitReturn {
            agent: temporary.agent.clone(),
            original_provider_id: temporary.original_cli.clone(),
            original_model: temporary.original_model.clone(),
            original_tier: temporary.original_tier,
            fallback_provider_id: temporary.cli.clone(),
            fallback_model: temporary.model.clone(),
            release_at_ms,
        });
        schedule_limit_return(app.clone(), release_at_ms);
    }
    state
        .temporary_overrides
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(temporary.agent.clone(), temporary);
    emit_overrides_changed(app, state);
}

/// Releases expired `(provider_id, model)` limits and restores any agents whose
/// `UsageLimit` temporary overrides were waiting for quota renewal.
pub async fn apply_released_limit_returns(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let now_ms = now_millis_u64();
    let released = state.usage.release_expired_limits(now_ms);
    for (provider_id, _) in &released.released_keys {
        state.usage.invalidate_provider(provider_id);
    }
    let mut restored_agents: Vec<Agent> = Vec::new();
    if !released.returns.is_empty() {
        let mut overrides = state
            .temporary_overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        for ret in released.returns {
            state.usage.invalidate_provider(&ret.original_provider_id);
            let should_remove = overrides.get(&ret.agent).is_some_and(|ov| {
                ov.reason == OverrideReason::UsageLimit
                    && ov.original_cli == ret.original_provider_id
            });
            if should_remove {
                overrides.remove(&ret.agent);
                restored_agents.push(ret.agent);
            }
        }
    }
    for agent in &restored_agents {
        state.sessions.retire_agent(agent).await;
    }
    if !restored_agents.is_empty() {
        emit_overrides_changed(app, &state);
    }
}

/// Schedules an automatic timer to fire at `release_at_ms` (`resetsAt + 30s` or 15 min recheck)
/// so agents return to their original model once the quota window renews.
pub fn schedule_limit_return(app: AppHandle, release_at_ms: u64) {
    let now_ms = now_millis_u64();
    let wait_ms = release_at_ms.saturating_sub(now_ms);
    tauri::async_runtime::spawn(async move {
        if wait_ms > 0 {
            tokio::time::sleep(Duration::from_millis(wait_ms)).await;
        }
        apply_released_limit_returns(&app).await;
    });
}
