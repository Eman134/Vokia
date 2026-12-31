use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentProfile};
use crate::claude::{ClaudeError, TurnUsage};
use crate::events::VokiaEvent;
use crate::permissions::ExecutionMode;
use crate::providers::{ModelTier, ProviderRegistry};
use crate::state::AppState;

use super::super::emit::emit;
use super::super::error::FlowError;
use super::super::fallback::{
    economy_target, handle_provider_auth_or_billing, install_override, mark_cooldown, now_millis_u64, offer_switch,
    schedule_limit_return, AgentStop, LlmTarget, OverrideReason, ResolvedCandidate, SwitchOffer, SwitchPlace,
    TemporaryOverride, DEFAULT_COOLDOWN_SECS,
};

// Primeiro provedor que bateu no limite: é para ele que o agente volta quando o limite libera.
struct LimitedOrigin {
    cli: String,
    model: String,
    tier: Option<ModelTier>,
    release_at_ms: u64,
}

// Alvo com que o agente começaria o turno: é o "original" de um desvio quando nada bateu no limite.
struct Primary {
    cli: String,
    model: String,
    tier: Option<ModelTier>,
    reasoning_effort: Option<String>,
}

impl Primary {
    fn of(app: &AppHandle, state: &AppState, profile: &AgentProfile, global_active: Option<&LlmTarget>) -> Self {
        let providers = app.state::<ProviderRegistry>();
        if let Some(target) = economy_target(profile, &providers, state.economy.level()) {
            return Self {
                cli: target.cli.clone(),
                model: target.model.clone().unwrap_or_default(),
                tier: target.model_tier,
                reasoning_effort: target.reasoning_effort.clone(),
            };
        }
        let reasoning_effort = profile.reasoning_effort.clone();
        match global_active.filter(|_| profile.follow_default_llm) {
            Some(global) => Self {
                cli: global.cli.clone(),
                model: global.model.clone().unwrap_or_default(),
                tier: global.model_tier,
                reasoning_effort,
            },
            None => Self {
                cli: profile.cli.clone(),
                model: profile.model.clone(),
                tier: profile.model_tier,
                reasoning_effort,
            },
        }
    }
}

// Turno que terminou sem provedor: o que é preciso para perguntar ao usuário onde continuar.
pub(in crate::orchestrator) struct StoppedTurn {
    pub place: SwitchPlace,
    pub mode: ExecutionMode,
    // Nenhum candidato chegou a ser tentado: a cadeia já estava esgotada antes do turno.
    pub untried: bool,
    pub request: Option<String>,
    pub cwd_override: Option<String>,
}

// Percorre os provedores de um agente: decide se a falha de um candidato passa ao seguinte e registra o substituto.
// Etapas da equipe e threads avulsas usam este mesmo objeto.
pub(in crate::orchestrator) struct Failover<'a> {
    app: &'a AppHandle,
    state: &'a AppState,
    agent: &'a Agent,
    profile: &'a AgentProfile,
    primary: Primary,
    pub(super) reason: Option<OverrideReason>,
    expires_at: Option<u64>,
    original_limited: Option<LimitedOrigin>,
    pub(super) failed_from: Option<(String, String)>,
    stopped_at: Option<(String, String)>,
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
            primary: Primary::of(app, state, profile, global_active),
            reason: None,
            expires_at: None,
            original_limited: None,
            failed_from: None,
            stopped_at: None,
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
        self.stopped_at = Some((candidate.cli.clone(), candidate.model.clone()));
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
            self.limited(candidate, limit_entry.release_at_ms);
            if can_failover {
                mark_cooldown(state, &candidate.cli, &candidate.model);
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
            .is_some_and(|active| {
                active.cli == candidate.cli && (active.model == candidate.model || active.original_cli != active.cli)
            })
    }

    pub(in crate::orchestrator) fn stamp_usage(&self, usage: &mut TurnUsage, candidate: &ResolvedCandidate, idx: usize) {
        usage.provider = Some(candidate.cli.clone());
        usage.economy_mode = candidate.economy_mode.then_some(true);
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
        let (original_cli, original_model, original_tier) = self.original_target();
        let temporary = TemporaryOverride {
            agent: self.agent.clone(),
            cli: candidate.cli.clone(),
            model: candidate.model.clone(),
            model_tier: candidate.model_tier,
            reasoning_effort: candidate.reasoning_effort.clone(),
            command: candidate.command.clone(),
            original_cli,
            original_model,
            original_tier,
            original_reasoning_effort: self.primary.reasoning_effort.clone(),
            reason,
            applied_at: now_millis_u64(),
            expires_at: self.expires_at,
        };
        let release_at_ms = self.original_limited.as_ref().map(|limited| limited.release_at_ms);
        install_override(self.app, self.state, temporary, release_at_ms);
    }

    // A falha do turno segue para a conversa de qualquer jeito: não conseguir perguntar só fica registrado.
    pub(in crate::orchestrator) fn offer_switch(&self, turn: StoppedTurn, error: &FlowError) {
        let provider_failed = matches!(error, FlowError::ProviderDisabled { .. })
            || error.is_limit()
            || error.is_model_unavailable()
            || error.auth_or_billing().is_some();
        if !turn.untried && !provider_failed {
            return;
        }
        let Some((failed, stop)) = self.stop_point(turn.untried) else {
            return;
        };
        let reason = if turn.untried {
            crate::i18n::text(crate::i18n::locale_from_app(self.app), "claudeError.limitSummary").to_string()
        } else {
            error.user_message_in(crate::i18n::locale_from_app(self.app))
        };
        let offered = offer_switch(SwitchOffer {
            app: self.app,
            state: self.state,
            agent: self.agent,
            profile: Some(self.profile),
            place: turn.place,
            mode: turn.mode,
            failed,
            stop: Some(stop),
            request: turn.request,
            cwd_override: turn.cwd_override,
            reason,
        });
        if let Err(failure) = offered {
            crate::diagnostics::log_warn!("[provider_switch] {}: {failure}", self.agent);
        }
    }

    // Sem tentativa, só o limite ainda ativo no provedor de origem explica a cadeia vazia.
    fn stop_point(&self, untried: bool) -> Option<((String, String), AgentStop)> {
        let (cli, model, tier) = self.original_target();
        let stop = |model: String, reason, release_at_ms| AgentStop {
            cli: cli.clone(),
            model,
            tier,
            reasoning_effort: self.primary.reasoning_effort.clone(),
            reason,
            release_at_ms,
        };
        if untried {
            let limit = self.state.usage.active_limit(&cli, now_millis_u64())?;
            let failed = (cli.clone(), limit.model.clone());
            return Some((failed, stop(limit.model, OverrideReason::UsageLimit, Some(limit.release_at_ms))));
        }
        let failed = self.stopped_at.clone()?;
        let reason = self.reason.unwrap_or(OverrideReason::ModelUnavailable);
        let release_at_ms = self.original_limited.as_ref().map(|limited| limited.release_at_ms);
        Some((failed, stop(model, reason, release_at_ms)))
    }

    fn original_target(&self) -> (String, String, Option<ModelTier>) {
        if let Some(limited) = &self.original_limited {
            return (limited.cli.clone(), limited.model.clone(), limited.tier);
        }
        let primary = &self.primary;
        (primary.cli.clone(), primary.model.clone(), primary.tier)
    }
}
