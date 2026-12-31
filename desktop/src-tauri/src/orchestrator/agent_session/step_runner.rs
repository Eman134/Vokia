use std::time::Instant;

use tauri::{Manager, State};

use crate::agents::{Agent, AgentProfile};
use crate::claude::Reply;
use crate::db::UsageOutcome;
use crate::events::VokiaEvent;
use crate::providers::ProviderRegistry;
use crate::session_key::SessionKey;
use crate::usage::UsageLimitGate;

use super::call::AgentCall;
use super::failover::{Failover, StoppedTurn};
use super::handoff::{detect_previous_provider, record_provider_switch_card_activity};
use super::provider_session::{decode_provider_session, encode_provider_session};
use super::session_store::SessionStore;
use super::settings::grants_per_session;
use super::step::{StepReply, interrupted_error};
use super::super::console::ConsoleSink;
use super::super::economy::ModelPolicy;
use super::super::emit::{emit, report_limits};
use super::super::error::FlowError;
use super::super::fallback::{load_global_active_llm, load_global_fallback, resolve_candidates_with, LlmTarget, ResolvedCandidate, SwitchPlace};
use super::super::flow::profile_of;
use super::super::prompts::StepPrompts;
use super::super::session_pool::{ExchangeSessions, Held};
use super::super::turns::{record_usage_with_outcome, Exchange};

// Contexto fixo de uma etapa: cada candidato da lista de provedores é tentado com ele até um responder.
pub(super) struct StepRunner<'a> {
    pub(super) exchange: &'a Exchange<'a>,
    pub(super) agent: &'a Agent,
    pub(super) prompts: &'a StepPrompts,
    pub(super) console: &'a ConsoleSink<'a>,
    pub(super) profile: &'a AgentProfile,
    pub(super) providers: State<'a, ProviderRegistry>,
    pub(super) global_active: Option<LlmTarget>,
    pub(super) store: SessionStore<'a>,
    stop_epoch: u64,
    pub(super) grant_per_session: bool,
    pub(super) per_step: bool,
}

// Um candidato em tentativa: posição na lista e provedor anterior, que decide o repasse de contexto.
pub(super) struct CandidateRun<'c> {
    pub(super) candidate: &'c ResolvedCandidate,
    pub(super) idx: usize,
    pub(super) current_provider: (String, String),
    pub(super) previous_provider: Option<(String, String)>,
}

pub(super) async fn run_step(
    exchange: &Exchange<'_>,
    sessions: &mut ExchangeSessions<'_>,
    agent: &Agent,
    prompts: &StepPrompts,
    console: &ConsoleSink<'_>,
) -> Result<StepReply, FlowError> {
    let (runner, candidates) = StepRunner::prepare(exchange, agent, prompts, console, sessions.is_per_step())?;
    let mut failover = Failover::new(exchange.app, exchange.state, agent, runner.profile, runner.global_active.as_ref());
    let result = runner.first_answer(sessions, &candidates, &mut failover).await;
    if let Err(error) = &result {
        failover.offer_switch(runner.stopped_turn(candidates.is_empty()), error);
    }
    result
}

impl<'a> StepRunner<'a> {
    fn prepare(
        exchange: &'a Exchange<'a>,
        agent: &'a Agent,
        prompts: &'a StepPrompts,
        console: &'a ConsoleSink<'a>,
        per_step: bool,
    ) -> Result<(Self, Vec<ResolvedCandidate>), FlowError> {
        let Exchange { app, state, project, key, team, orchestration, .. } = exchange;
        let profile = profile_of(team, agent)?;
        let providers = app.state::<ProviderRegistry>();
        let global_active = load_global_active_llm(app);
        let global_fallback = load_global_fallback(app);
        let route = super::super::routing::route_step(
            app,
            state,
            *orchestration,
            key.project_id,
            exchange.item_id,
            exchange.request,
            agent,
        );
        let candidates = resolve_candidates_with(
            agent,
            profile,
            &providers,
            state,
            global_active.as_ref(),
            &global_fallback,
            Some(project.mode),
            &ModelPolicy {
                agent: Some(agent.clone()),
                route: route.clone(),
            },
        );
        if let (Some(route), Some(first)) = (&route, candidates.first()) {
            emit(
                app,
                VokiaEvent::StepRouted {
                    project_id: key.project_id,
                    agent: agent.clone(),
                    item_id: exchange.item_id.map(str::to_string),
                    class: route.class,
                    tier: route.tier,
                    model: first.model.clone(),
                    effort: route.effort.clone(),
                    reasons: route.reasons.clone(),
                    user_chosen: route.user_chosen,
                },
            )?;
        }
        let grant_per_session = grants_per_session(app)?;
        let store = SessionStore {
            app,
            key: SessionKey {
                project_id: key.project_id,
                agent: agent.clone(),
            },
        };
        let stop_epoch = state.sessions.stop_epoch(&store.key);
        let runner = Self {
            exchange,
            agent,
            prompts,
            console,
            profile,
            providers,
            global_active,
            store,
            stop_epoch,
            grant_per_session,
            per_step,
        };
        Ok((runner, candidates))
    }

    pub(super) fn project_id(&self) -> i64 {
        self.exchange.key.project_id
    }

    pub(super) fn stopped_by_user(&self) -> bool {
        self.exchange.state.sessions.stop_epoch(&self.store.key) != self.stop_epoch
    }

    async fn first_answer(
        &self,
        sessions: &mut ExchangeSessions<'_>,
        candidates: &[ResolvedCandidate],
        failover: &mut Failover<'_>,
    ) -> Result<StepReply, FlowError> {
        for (idx, candidate) in candidates.iter().enumerate() {
            let has_backup = idx + 1 < candidates.len();
            if let Some(reply) = self.try_candidate(sessions, candidate, idx, has_backup, failover).await? {
                return Ok(reply);
            }
        }
        Err(crate::orchestrator::fallback::no_provider_error(self.exchange.app, self.exchange.team.name_of(self.agent)))
    }

    fn stopped_turn(&self, untried: bool) -> StoppedTurn {
        let exchange = self.exchange;
        StoppedTurn {
            place: SwitchPlace {
                project_id: self.project_id(),
                room_id: None,
                channel_id: exchange.channel_id,
                item_id: exchange.item_id.map(str::to_string),
            },
            mode: exchange.project.mode,
            untried,
            request: Some(exchange.original_request.to_string()),
            cwd_override: None,
        }
    }

    // `None` passa ao próximo candidato; erro encerra a etapa.
    async fn try_candidate(
        &self,
        sessions: &mut ExchangeSessions<'_>,
        candidate: &ResolvedCandidate,
        idx: usize,
        has_backup: bool,
        failover: &mut Failover<'_>,
    ) -> Result<Option<StepReply>, FlowError> {
        self.console.reset_acted();
        let Some(mut call) = self.build_call(candidate)? else {
            return Ok(None);
        };
        let stored_session = self.store.load().ok().flatten();
        if !self.per_step && !call.adapter.supports_live_session() {
            call.resume_session = stored_session
                .as_deref()
                .and_then(|stored| decode_provider_session(stored, &candidate.cli, &candidate.model, self.exchange.item_id));
        }
        let first = sessions.opened.insert(self.agent.clone());
        let mut held = sessions.hold(self.agent).await;
        if first {
            held.guard.begin_exchange();
        }
        let current_provider = (candidate.cli.clone(), candidate.model.clone());
        let previous_provider = detect_previous_provider(
            failover.failed_from.as_ref(),
            held.guard.provider_key.as_ref(),
            stored_session.as_deref(),
            &current_provider,
        );
        let run = CandidateRun { candidate, idx, current_provider, previous_provider };
        let _ = emit(
            self.exchange.app,
            VokiaEvent::AgentRunningOn {
                project_id: self.project_id(),
                agent: self.agent.clone(),
                cli: candidate.cli.clone(),
                model: candidate.model.clone(),
            },
        );
        let handoff = self
            .prepare_session(&mut held, &mut call, &run, failover.reason, stored_session.is_some())
            .await?;
        let prompts = handoff.as_ref().unwrap_or(self.prompts);
        let started = Instant::now();
        let result = self.attempt(&mut held, &mut call, prompts, first).await;
        self.record_spent(&call, candidate, idx, failover, started);
        match result {
            Ok(reply) => self.complete(&mut held, &call, &run, failover, reply).map(Some),
            Err(_) if self.stopped_by_user() => Err(interrupted_error(self.exchange.app)),
            Err(error) => {
                let acted = self.console.has_acted() || call.has_collected_actions();
                failover.on_failure(candidate, UsageLimitGate::can_failover(acted, has_backup), error)?;
                held.guard.degrade().await;
                Ok(None)
            }
        }
    }

    fn record_spent(
        &self,
        call: &AgentCall,
        candidate: &ResolvedCandidate,
        idx: usize,
        failover: &Failover<'_>,
        started: Instant,
    ) {
        let outcome = UsageOutcome::of_failure(self.stopped_by_user());
        for mut usage in call.take_spent() {
            failover.stamp_usage(&mut usage, candidate, idx);
            record_usage_with_outcome(self.exchange, self.agent, &mut usage, started.elapsed().as_millis() as u64, outcome);
        }
    }

    fn complete(
        &self,
        held: &mut Held,
        call: &AgentCall,
        run: &CandidateRun<'_>,
        failover: &Failover<'_>,
        reply: Reply,
    ) -> Result<StepReply, FlowError> {
        let exchange = self.exchange;
        let candidate = run.candidate;
        failover.register_override(candidate);
        if let (Some(previous), Some(item_id)) = (run.previous_provider.as_ref(), exchange.item_id) {
            record_provider_switch_card_activity(
                exchange.app,
                self.project_id(),
                item_id,
                previous,
                &run.current_provider,
                failover.reason,
            );
        }
        let live = call.adapter.supports_live_session();
        if !self.per_step && !live {
            if let Some(session_id) = reply.session_id.as_deref() {
                self.store.save(&encode_provider_session(&candidate.cli, &candidate.model, exchange.item_id, session_id))?;
            }
        }
        if !live {
            held.guard.provider_key = Some(run.current_provider.clone());
        }
        report_limits(exchange.app, reply.limits)?;
        let outcome = call
            .collected
            .lock()
            .map(|mut collected| std::mem::take(&mut *collected))
            .unwrap_or_default();
        let mut usage = reply.usage.unwrap_or_default();
        failover.stamp_usage(&mut usage, candidate, run.idx);
        let activity = Some(reply.activity)
            .filter(|activity| activity.thinking_ms.is_some() || !activity.tools.is_empty() || activity.plan.is_some());
        Ok(StepReply {
            text: reply.text,
            outcome,
            published: activity.clone(),
            activity,
            usage: Some(usage),
        })
    }
}
