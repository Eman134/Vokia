use std::time::Instant;

use crate::db::UsageOutcome;
use crate::i18n::Locale;
use crate::providers::ProviderRegistry;

use super::agent_session::{interrupted_error, Failover, StoppedTurn};
use super::ephemeral_turn::{EphemeralTurnOutput, MemberRunner};
use super::error::FlowError;
use super::fallback::{
    handle_provider_auth_or_billing, mark_cooldown, now_millis_u64, offer_switch, resolve_model_for_provider,
    schedule_limit_return, ResolvedCandidate, SwitchOffer, SwitchPlace,
};

pub(crate) fn resolve_direct_candidate(
    profile: &crate::agents::AgentProfile,
    providers: &ProviderRegistry,
    locale: Locale,
) -> Result<ResolvedCandidate, FlowError> {
    let provider = providers.get(&profile.cli).ok().filter(|p| p.enabled).ok_or_else(|| {
        FlowError::CliUnavailable(crate::i18n::format(
            locale,
            "ephemeral.providerDisabled",
            &[("provider", &profile.cli)],
        ))
    })?;
    let base_model = resolve_model_for_provider(&provider, None, &profile.model);
    let reasoning_effort = provider.effort_or_default(profile.reasoning_effort.clone(), None, &base_model);
    let model = provider.resolve_model_with_effort(&base_model, reasoning_effort.as_deref());
    Ok(ResolvedCandidate {
        cli: provider.id.clone(),
        model,
        model_tier: None,
        reasoning_effort,
        command: provider.default_command.clone(),
        provider,
    })
}

// Thread aberta direto com o provedor: sem lista de substitutos, a troca de modelo é decisão do usuário.
impl MemberRunner<'_> {
    pub(super) async fn run_direct(
        &self,
        candidate: &ResolvedCandidate,
    ) -> Result<EphemeralTurnOutput, FlowError> {
        self.console.reset_acted();
        self.announce(candidate);
        let mut call = self.build_call(candidate, self.stored_session(candidate))?;
        let started = Instant::now();
        let result = self.ask(&mut call).await;
        self.record_spent(&call, candidate, started);
        match result {
            Ok(mut reply) => {
                if let Some(usage) = reply.usage.as_mut() {
                    usage.provider = Some(candidate.cli.clone());
                    if usage.model.as_deref().is_none_or(|m| m.trim().is_empty()) {
                        usage.model = Some(candidate.model.clone());
                    }
                    self.record_usage(usage, started, UsageOutcome::Ok);
                }
                self.complete(&call, candidate, reply)
            }
            Err(_) if self.request.stop.is_stopped() => Err(interrupted_error(self.app)),
            Err(error) => {
                let acted = self.console.has_acted() || call.has_collected_actions();
                self.settle_failure(candidate, &error);
                let retriable = error.is_limit() || error.is_model_unavailable() || error.auth_or_billing().is_some();
                if retriable && !acted && self.offer_alternatives(candidate, &error)? {
                    return Ok(EphemeralTurnOutput {
                        text: String::new(),
                        activity: None,
                        usage: None,
                        delegations: Vec::new(),
                        provider_id: candidate.cli.clone(),
                        fallback_decision_opened: true,
                    });
                }
                Err(error)
            }
        }
    }

    fn settle_failure(&self, candidate: &ResolvedCandidate, error: &FlowError) {
        if let Some((err_provider, reason)) = error.auth_or_billing() {
            let target_provider = err_provider.unwrap_or(&candidate.cli).to_string();
            handle_provider_auth_or_billing(self.app, self.state, &target_provider, &reason);
        } else if error.is_limit() {
            let resets_at = error.usage_limit().map(|limit| limit.resets_at).filter(|&at| at > 0);
            let entry =
                self.state.usage.mark_limit_reached(&candidate.cli, &candidate.model, resets_at, now_millis_u64());
            schedule_limit_return(self.app.clone(), entry.release_at_ms);
        } else if !error.is_model_unavailable() {
            return;
        }
        mark_cooldown(self.state, &candidate.cli, &candidate.model);
    }

    // Devolve se abriu a decisão de troca de modelo; sem alternativa, a falha segue para a thread.
    fn offer_alternatives(&self, candidate: &ResolvedCandidate, error: &FlowError) -> Result<bool, FlowError> {
        offer_switch(SwitchOffer {
            app: self.app,
            state: self.state,
            agent: self.agent,
            profile: None,
            place: self.switch_place(),
            mode: self.mode,
            failed: (candidate.cli.clone(), candidate.model.clone()),
            stop: None,
            request: None,
            cwd_override: self.request.cwd_override.clone(),
            reason: error.user_message_in(self.locale),
        })
    }

    pub(super) fn ask_where_to_continue(&self, failover: &Failover<'_>, untried: bool, error: &FlowError) {
        let turn = StoppedTurn {
            place: self.switch_place(),
            mode: self.mode,
            untried,
            request: None,
            cwd_override: self.request.cwd_override.clone(),
        };
        failover.offer_switch(turn, error);
    }

    fn switch_place(&self) -> SwitchPlace {
        SwitchPlace {
            project_id: self.origin.project_id,
            room_id: Some(self.request.room_id.clone()),
            channel_id: None,
            item_id: None,
        }
    }
}
