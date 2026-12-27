use std::time::Instant;

use crate::claude::TurnUsage;
use crate::db::UsageOutcome;

use super::agent_session::{compact_percent, decode_provider_session, encode_provider_session, AgentCall};
use super::economy::EconomyLevel;
use super::ephemeral_llm::record_thread_usage;
use super::ephemeral_runtime::{EphemeralRuntime, SessionLoad};
use super::ephemeral_turn::MemberRunner;
use super::fallback::ResolvedCandidate;
use super::session_policy::rotation_due_for_economy;

// Sessão do provedor em que o agente continua a conversa da thread.
impl MemberRunner<'_> {
    fn session_owner(&self, candidate: &ResolvedCandidate) -> String {
        if self.request.direct_provider {
            format!("provider:{}", candidate.cli)
        } else {
            self.agent.as_str().to_string()
        }
    }

    fn session_slot<'c>(&self, candidate: &'c ResolvedCandidate) -> Option<&'c str> {
        candidate.reasoning_effort.as_deref().filter(|_| self.request.direct_provider)
    }

    pub(super) fn stored_session(&self, candidate: &ResolvedCandidate) -> Option<String> {
        let stored = EphemeralRuntime::global().session_of(&self.request.room_id, &self.session_owner(candidate))?;
        decode_provider_session(&stored, &candidate.cli, &candidate.model, self.session_slot(candidate))
    }

    // Tokens da sessão que ficou cara demais para continuar. Só recomeça quem tem o histórico para abrir a nova; na
    // conversa direta com o provedor quem compacta é o usuário.
    pub(super) fn rotation_due(&self, candidate: &ResolvedCandidate) -> Option<u64> {
        let request = self.request;
        if request.direct_provider || request.command.is_some() || request.opening_prompt.is_none() {
            return None;
        }
        let load = EphemeralRuntime::global().load_of(&request.room_id, &self.session_owner(candidate));
        let economic = matches!(self.state.economy.level(), EconomyLevel::Economic);
        rotation_due_for_economy(load.turns, &load.context(), compact_percent(self.app), economic).then_some(load.tokens)
    }

    pub(super) fn save_session(&self, call: &AgentCall, candidate: &ResolvedCandidate, id: Option<&str>, usage: Option<&TurnUsage>) {
        let resumable = !self.request.direct_provider || call.keeps_session();
        let Some(id) = id.filter(|id| resumable && !id.trim().is_empty()) else {
            return;
        };
        let runtime = EphemeralRuntime::global();
        let (room_id, owner) = (&self.request.room_id, self.session_owner(candidate));
        let previous = call.resume_session.as_ref().map(|_| runtime.load_of(room_id, &owner));
        let session = encode_provider_session(&candidate.cli, &candidate.model, self.session_slot(candidate), id);
        runtime.save_session(self.app, room_id, &owner, session, SessionLoad::after_turn(previous, usage));
    }

    pub(super) fn record_usage(&self, usage: &mut TurnUsage, started: Instant, outcome: UsageOutcome) {
        let elapsed = started.elapsed().as_millis() as u64;
        record_thread_usage(self.app, self.request.project_id, self.agent, usage, elapsed, outcome);
    }

    pub(super) fn record_spent(&self, call: &AgentCall, candidate: &ResolvedCandidate, started: Instant) {
        let outcome = UsageOutcome::of_failure(self.request.stop.is_stopped());
        for mut usage in call.take_spent() {
            usage.provider = Some(candidate.cli.clone());
            self.record_usage(&mut usage, started, outcome);
        }
    }
}
