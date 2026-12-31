use std::sync::Arc;

use crate::claude::{Access, ProjectAccess, Reply};
use crate::events::{CompactionScope, VokiaEvent};
use crate::permissions::PermissionGate;
use crate::session_key::SessionKey;
use crate::steering::SteerInbox;

use super::call::AgentCall;
use super::handoff::{build_handoff_prompts, handoff_reason_label};
use super::opening::build_opening_prompts;
use super::provider_session::fresh_reply;
use super::settings::compact_percent;
use super::step_runner::{CandidateRun, StepRunner};
use super::super::emit::emit;
use super::super::error::FlowError;
use super::super::flow::requeue_steer;
use super::super::fallback::OverrideReason;
use super::super::prompts::StepPrompts;
use super::super::session_policy::{call_mode, CallMode, CHARS_PER_TOKEN};
use super::super::session_pool::Held;
use super::tool_access::has_builtin_tools;

impl StepRunner<'_> {
    // Troca de provedor ou rotação da sessão recomeçam com o repasse do contexto em vez do prompt da etapa.
    pub(super) async fn prepare_session(
        &self,
        held: &mut Held,
        call: &mut AgentCall,
        run: &CandidateRun<'_>,
        reason: Option<OverrideReason>,
        has_stored_session: bool,
    ) -> Result<Option<StepPrompts>, FlowError> {
        let provider_switched = run.previous_provider.is_some();
        held.guard.compact_percent = compact_percent(self.exchange.app);
        held.guard.economic = matches!(
            self.exchange.state.economy.level(),
            crate::orchestrator::economy::EconomyLevel::Economic
        );
        let rotating = (held.guard.live.is_some() || has_stored_session) && held.guard.rotation_due();
        let handoff = if provider_switched || rotating {
            Some(self.handoff_prompts(held, run, reason, rotating)?)
        } else if call.resume_session.is_none() && !held.guard.continues_conversation_of(self.exchange.item_id) {
            build_opening_prompts(self.exchange, self.agent, self.prompts)
        } else {
            None
        };
        if provider_switched {
            held.guard.session_id = None;
            call.resume_session = None;
        }
        if run.idx > 0 {
            held.guard.degrade().await;
        }
        if held.guard.live.is_none() {
            self.exchange.state.sessions.make_room(&held.slot, self.exchange.key.project_id).await;
        }
        if !self.grant_per_session {
            held.guard.forget_grants();
        }
        Ok(handoff)
    }

    fn handoff_prompts(
        &self,
        held: &Held,
        run: &CandidateRun<'_>,
        reason: Option<OverrideReason>,
        rotating: bool,
    ) -> Result<StepPrompts, FlowError> {
        let exchange = self.exchange;
        let provider_switched = run.previous_provider.is_some();
        let label = handoff_reason_label(crate::i18n::locale_from_app(exchange.app), reason, provider_switched, rotating);
        let handoff = build_handoff_prompts(
            exchange,
            self.agent,
            self.prompts,
            run.previous_provider.as_ref(),
            &run.current_provider,
            Some(&label),
            held.guard.context.window,
        );
        if rotating && !provider_switched {
            emit(
                exchange.app,
                VokiaEvent::ContextCompacted {
                    project_id: self.project_id(),
                    agent: self.agent.clone(),
                    item_id: exchange.item_id.map(str::to_string),
                    scope: CompactionScope::Session,
                    before_tokens: held.guard.context.tokens,
                    after_tokens: (handoff.opening.chars().count() / CHARS_PER_TOKEN) as u64,
                },
            )?;
        }
        Ok(handoff)
    }

    // O turno fica visível para mensagens enquanto roda; o que ele não ler vira o próximo pedido do agente.
    pub(super) async fn attempt(
        &self,
        held: &mut Held,
        call: &mut AgentCall,
        prompts: &StepPrompts,
        first: bool,
    ) -> Result<Reply, FlowError> {
        // Registrado mesmo sem entrega no meio do turno: Parar e a conversa ocupada também precisam enxergá-lo.
        let segment = self.console.segment();
        let replies_before = segment.reply_count();
        let (guard, inbox) = self.exchange.state.steering.register(segment);
        let mut inbox = call.adapter.supports_steer().then_some(inbox);
        let result = self.attempt_reply(held, call, prompts, first, inbox.as_mut()).await;
        drop(guard);
        if let Some(inbox) = inbox {
            let answered = segment.reply_count() - replies_before;
            self.requeue(inbox.into_undelivered(result.is_err(), answered))?;
        }
        result
    }

    // Parar o agente descarta também o que ele ainda não tinha lido.
    fn requeue(&self, undelivered: Vec<String>) -> Result<(), FlowError> {
        if undelivered.is_empty() || self.stopped_by_user() {
            return Ok(());
        }
        let exchange = self.exchange;
        let key = SessionKey { project_id: self.project_id(), agent: self.agent.clone() };
        // Um pedido só: cada um entraria na frente do anterior e a ordem do usuário se inverteria.
        let request = undelivered.join("\n\n");
        requeue_steer(exchange.app, exchange.state, key, &request, exchange.item_id, exchange.channel_id)
    }

    async fn attempt_reply(
        &self,
        held: &mut Held,
        call: &mut AgentCall,
        prompts: &StepPrompts,
        first: bool,
        mut inbox: Option<&mut SteerInbox>,
    ) -> Result<Reply, FlowError> {
        let exchange = self.exchange;
        let granted = Arc::clone(&held.guard.granted);
        let gate = PermissionGate {
            app: exchange.app,
            broker: &exchange.state.permissions,
            agent: self.agent.clone(),
            project_id: self.project_id(),
            granted: &granted,
            grant_per_session: self.grant_per_session,
            item_id: exchange.item_id.map(str::to_string),
            room_id: None,
        };
        let access = if call.adapter.has_tools() {
            Access::Project(ProjectAccess {
                extra_dirs: &self.profile.extra_dirs,
                builtin_tools: has_builtin_tools(self.agent),
                ..exchange.project
            })
        } else {
            Access::TextOnly
        };
        if call.adapter.supports_live_session() {
            let mode = if self.per_step {
                CallMode::Fresh
            } else {
                call_mode(held.guard.fresh_only)
            };
            if mode == CallMode::Live {
                let live = call
                    .adapter
                    .run_live(
                        &mut held.guard,
                        access,
                        gate.clone(),
                        &self.store,
                        call,
                        prompts,
                        first,
                        self.console,
                        exchange.state.sessions.adapters(),
                        inbox.as_deref_mut(),
                    )
                    .await?;
                if let Some(reply) = live {
                    return Ok(reply);
                }
            }
        }
        // Sem sessão viva não há onde acumular aprovações: cada comando pergunta de novo.
        let gate = PermissionGate {
            grant_per_session: false,
            ..gate
        };
        self.fresh_attempt(held, call, access, gate, prompts, inbox).await
    }

    // Retomada que falha por motivo que não seja limite ou modelo indisponível recomeça do zero, desde que o agente
    // ainda não tenha feito nada: reenviar o pedido depois disso repetiria edições, cards e delegações.
    async fn fresh_attempt(
        &self,
        held: &Held,
        call: &mut AgentCall,
        access: Access<'_>,
        gate: PermissionGate<'_>,
        prompts: &StepPrompts,
        mut inbox: Option<&mut SteerInbox>,
    ) -> Result<Reply, FlowError> {
        let adapters = self.exchange.state.sessions.adapters();
        let message = if call.resume_session.is_some() {
            &prompts.follow_up
        } else {
            &prompts.opening
        };
        let result = fresh_reply(access, gate.clone(), &held.slot.pid, call, message, self.console, adapters, inbox.as_deref_mut())
            .await
            .map_err(FlowError::Claude);
        match result {
            Err(error)
                if call.resume_session.is_some()
                    && !self.stopped_by_user()
                    && !error.is_limit()
                    && !error.is_model_unavailable()
                    && !self.console.has_acted()
                    && !call.has_collected_actions() =>
            {
                self.store.clear()?;
                call.resume_session = None;
                fresh_reply(access, gate, &held.slot.pid, call, &prompts.opening, self.console, adapters, inbox)
                    .await
                    .map_err(FlowError::Claude)
            }
            result => result,
        }
    }
}
