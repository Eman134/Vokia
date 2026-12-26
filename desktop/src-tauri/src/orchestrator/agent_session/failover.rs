use tauri::AppHandle;

use crate::agents::{Agent, AgentProfile};
use crate::claude::{ClaudeError, TurnUsage};
use crate::events::VokiaEvent;
use crate::providers::ModelTier;
use crate::state::AppState;
use crate::usage::UsageLimitReturn;

use super::super::emit::emit;
use super::super::error::FlowError;
use super::super::fallback::{
    emit_overrides_changed, handle_provider_auth_or_billing, mark_cooldown, now_millis_u64, schedule_limit_return,
    LlmTarget, OverrideReason, ResolvedCandidate, TemporaryOverride, DEFAULT_COOLDOWN_SECS,
};

// Primeiro provedor que bateu no limite: é para ele que o agente volta quando o limite libera.
struct LimitedOrigin {
    cli: String,
    model: String,
    tier: Option<ModelTier>,
    release_at_ms: u64,
}

// Percorre os provedores de um agente: decide se a falha de um candidato passa ao seguinte e registra o substituto.
// Etapas da equipe e threads avulsas usam este mesmo objeto.
pub(in crate::orchestrator) struct Failover<'a> {
    app: &'a AppHandle,
    state: &'a AppState,
    agent: &'a Agent,
    profile: &'a AgentProfile,
    global_active: Option<&'a LlmTarget>,
    pub(super) reason: Option<OverrideReason>,
    expires_at: Option<u64>,
    original_limited: Option<LimitedOrigin>,
    pub(super) failed_from: Option<(String, String)>,
}

impl<'a> Failover<'a> {
    pub(in crate::orchestrator) fn new(
        app: &'a AppHandle,
        state: &'a AppState,
        agent: &'a Agent,
        profile: &'a AgentProfile,
        global_active: Option<&'a LlmTarget>,
    ) -> Self {
        Self {
            app,
            state,
            agent,
            profile,
            global_active,
            reason: None,
            expires_at: None,
            original_limited: None,
            failed_from: None,
        }
    }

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

    // `Ok` segue para o próximo candidato; o erro devolvido encerra o turno.
    pub(in crate::orchestrator) fn on_failure(
        &mut self,
        candidate: &ResolvedCandidate,
        can_failover: bool,
        err: FlowError,
    ) -> Result<(), FlowError> {
        let (app, state) = (self.app, self.state);
        if let Some((err_provider, reason)) = err.auth_or_billing() {
            let target_provider = err_provider.unwrap_or(&candidate.cli).to_string();
            handle_provider_auth_or_billing(app, state, &target_provider, &reason);
            mark_cooldown(state, &candidate.cli, &candidate.model);
            if can_failover {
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
                self.limited(candidate, limit_entry.release_at_ms);
                return Ok(());
            }
        } else if err.is_model_unavailable() && can_failover {
            mark_cooldown(state, &candidate.cli, &candidate.model);
            self.unavailable(candidate, now_ms);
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

    // Turnos seguintes ao fallback já começam no substituto: sem falha na tentativa, só o desvio registrado o denuncia.
    fn runs_on_temporary_override(&self, candidate: &ResolvedCandidate) -> bool {
        self.state
            .temporary_overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(self.agent)
            .is_some_and(|active| active.cli == candidate.cli && active.model == candidate.model)
    }

    pub(in crate::orchestrator) fn stamp_usage(&self, usage: &mut TurnUsage, candidate: &ResolvedCandidate, idx: usize) {
        usage.provider = Some(candidate.cli.clone());
        if self.reason.is_some() || idx > 0 || self.runs_on_temporary_override(candidate) {
            usage.is_fallback = Some(true);
        }
        if usage.model.as_deref().is_none_or(|m| m.trim().is_empty()) {
            usage.model = Some(candidate.model.clone());
        }
    }

    // O candidato que respondeu depois de uma falha vira substituto temporário do provedor original.
    pub(in crate::orchestrator) fn register_override(&self, candidate: &ResolvedCandidate) {
        let Some(reason) = self.reason else {
            return;
        };
        let (app, state) = (self.app, self.state);
        let (original_cli, original_model, original_tier) = self.original_target();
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
            expires_at: self.expires_at,
        };
        state
            .temporary_overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(self.agent.clone(), temporary);
        if let (OverrideReason::UsageLimit, Some(limited)) = (reason, self.original_limited.as_ref()) {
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

    fn original_target(&self) -> (String, String, Option<ModelTier>) {
        if let Some(limited) = &self.original_limited {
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
