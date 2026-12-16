use crate::claude::ClaudeError;
use crate::events::VokiaEvent;
use crate::providers::ModelTier;
use crate::usage::{UsageLimitGate, UsageLimitReturn};

use super::call::AgentCall;
use super::step_runner::{CandidateRun, StepRunner};
use super::super::emit::emit;
use super::super::error::FlowError;
use super::super::fallback::{
    emit_overrides_changed, handle_provider_auth_or_billing, mark_cooldown, now_millis_u64, schedule_limit_return,
    OverrideReason, ResolvedCandidate, TemporaryOverride, DEFAULT_COOLDOWN_SECS,
};
use super::super::session_pool::Held;

// Primeiro provedor que bateu no limite: é para ele que o agente volta quando o limite libera.
pub(super) struct LimitedOrigin {
    cli: String,
    model: String,
    tier: Option<ModelTier>,
    release_at_ms: u64,
}

// O que passa de um candidato ao seguinte quando um provedor falha.
#[derive(Default)]
pub(super) struct Failover {
    pub(super) reason: Option<OverrideReason>,
    expires_at: Option<u64>,
    original_limited: Option<LimitedOrigin>,
    pub(super) failed_from: Option<(String, String)>,
}

impl Failover {
    fn limited(&mut self, candidate: &ResolvedCandidate, release_at_ms: u64) {
        self.expires_at = Some(release_at_ms);
        self.reason = Some(OverrideReason::UsageLimit);
        self.mark_failed(candidate);
        self.original_limited.get_or_insert_with(|| LimitedOrigin {
            cli: candidate.cli.clone(),
            model: candidate.model.clone(),
            tier: candidate.model_tier,
            release_at_ms,
        });
    }

    fn unavailable(&mut self, candidate: &ResolvedCandidate, now_ms: u64) {
        self.expires_at = Some(now_ms.saturating_add(DEFAULT_COOLDOWN_SECS * 1000));
        self.reason = Some(OverrideReason::ModelUnavailable);
        self.mark_failed(candidate);
    }

    fn mark_failed(&mut self, candidate: &ResolvedCandidate) {
        self.failed_from
            .get_or_insert_with(|| (candidate.cli.clone(), candidate.model.clone()));
    }
}

impl StepRunner<'_> {
    // `Ok` segue para o próximo candidato; o erro devolvido encerra a etapa.
    pub(super) async fn on_failure(
        &self,
        failover: &mut Failover,
        held: &mut Held,
        call: &AgentCall,
        run: &CandidateRun<'_>,
        err: FlowError,
    ) -> Result<(), FlowError> {
        let (app, state) = (self.exchange.app, self.exchange.state);
        let candidate = run.candidate;
        let acted = self.console.has_acted() || call.has_collected_actions();
        let can_failover = UsageLimitGate::can_failover(acted, run.has_backup);
        if let Some((err_provider, reason)) = err.auth_or_billing() {
            let target_provider = err_provider.unwrap_or(&candidate.cli).to_string();
            handle_provider_auth_or_billing(app, state, &target_provider, &reason);
            mark_cooldown(state, &candidate.cli, &candidate.model);
            if can_failover {
                held.guard.degrade().await;
                return Ok(());
            }
            return Err(FlowError::ProviderDisabled {
                provider: target_provider,
                reason,
            });
        }
        let now_ms = now_millis_u64();
        if err.is_limit() {
            let resets_at = err.usage_limit().map(|l| l.resets_at).filter(|&r| r > 0);
            let limit_entry = state.usage.mark_limit_reached(&candidate.cli, &candidate.model, resets_at, now_ms);
            schedule_limit_return(app.clone(), limit_entry.release_at_ms);
            if can_failover {
                mark_cooldown(state, &candidate.cli, &candidate.model);
                held.guard.degrade().await;
                failover.limited(candidate, limit_entry.release_at_ms);
                return Ok(());
            }
        } else if err.is_model_unavailable() && can_failover {
            mark_cooldown(state, &candidate.cli, &candidate.model);
            held.guard.degrade().await;
            failover.unavailable(candidate, now_ms);
            return Ok(());
        }
        if let FlowError::Claude(ClaudeError::ModelUnavailable { provider, model, detail }) = &err {
            let _ = emit(
                app,
                VokiaEvent::ModelUnavailable {
                    agent: self.agent.clone(),
                    provider: provider.clone(),
                    model: model.clone(),
                    detail: detail.clone(),
                },
            );
        }
        Err(err)
    }

    // O candidato que respondeu depois de uma falha vira substituto temporário do provedor original.
    pub(super) fn register_override(&self, failover: &Failover, candidate: &ResolvedCandidate) {
        let Some(reason) = failover.reason else {
            return;
        };
        let (app, state) = (self.exchange.app, self.exchange.state);
        let (original_cli, original_model, original_tier) = self.original_target(failover);
        let temporary = TemporaryOverride {
            agent: self.agent.clone(),
            cli: candidate.cli.clone(),
            model: candidate.model.clone(),
            model_tier: candidate.model_tier,
            reasoning_effort: candidate.reasoning_effort.clone(),
            command: candidate.command.clone(),
            original_cli: original_cli.clone(),
            original_model: original_model.clone(),
            original_tier,
            original_reasoning_effort: self.profile.reasoning_effort.clone(),
            reason,
            applied_at: now_millis_u64(),
            expires_at: failover.expires_at,
        };
        state
            .temporary_overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(self.agent.clone(), temporary);
        if let (OverrideReason::UsageLimit, Some(limited)) = (reason, failover.original_limited.as_ref()) {
            state.usage.register_limit_return(UsageLimitReturn {
                agent: self.agent.clone(),
                original_provider_id: original_cli,
                original_model,
                original_tier,
                fallback_provider_id: candidate.cli.clone(),
                fallback_model: candidate.model.clone(),
                release_at_ms: limited.release_at_ms,
            });
            schedule_limit_return(app.clone(), limited.release_at_ms);
        }
        emit_overrides_changed(app, state);
    }

    fn original_target(&self, failover: &Failover) -> (String, String, Option<ModelTier>) {
        if let Some(limited) = &failover.original_limited {
            return (limited.cli.clone(), limited.model.clone(), limited.tier);
        }
        let profile = self.profile;
        if profile.follow_default_llm {
            if let Some(global) = self.global_active.as_ref() {
                return (global.cli.clone(), global.model.clone().unwrap_or_default(), global.model_tier);
            }
        }
        (profile.cli.clone(), profile.model.clone(), profile.model_tier)
    }
}
