use std::time::Instant;

use tauri::Manager;

use crate::agents::Agent;
use crate::events::{AgentState, Speaker};
use crate::i18n::Locale;
use crate::mcp::McpState;
use crate::orchestration::policy;
use crate::providers::ToolTransport;
use crate::session_key::SessionKey;
use crate::state::AppState;
use crate::task::TaskOutcome;

use super::counters::{Counters, Step, resolve};
use super::decisions::escalate_limit;
use super::exchange::Exchange;
use super::gates::{has_pending_decision_for, has_pending_queued_job, load_recent_work_steps_for, speaker_usage_limit_paused, with_cache};
use super::super::agent_session::ask_step;
use super::super::continuation::{
    classify_turn_failure, load_continuation_config, ContinuationDecision, ContinuationGuard,
    PlanContinuation, TurnEndInput, TurnFailureKind,
};
use super::super::emit::emit_state;
use super::super::error::FlowError;
use super::super::goal::Trigger;
use super::super::prompts::{StepPrompts, ToolPromptMode};
use super::super::session_pool::ExchangeSessions;
use super::telemetry::emit_turn_continuation;
use super::turn::{Attachments, Turn};

pub(super) struct TurnWaitersGuard<'a> {
    state: &'a AppState,
    key: &'a SessionKey,
}

impl TurnWaitersGuard<'_> {
    pub(super) fn set(&self, requesters: &[Agent]) {
        if let Ok(mut flow) = self.state.flow.lock() {
            if requesters.is_empty() {
                flow.turn_waiters.remove(self.key);
            } else {
                flow.turn_waiters
                    .insert(self.key.clone(), requesters.to_vec());
            }
        }
    }
}

impl Drop for TurnWaitersGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut flow) = self.state.flow.lock() {
            flow.turn_waiters.remove(self.key);
        }
    }
}

pub(in crate::orchestrator) struct ExchangeOutcome {
    pub(in crate::orchestrator) outcome: TaskOutcome,
    // Quando uma delegação serial dentro da troca terminou em um worker diferente de quem abriu a sessão.
    pub(in crate::orchestrator) serial_worker: Option<Agent>,
}

pub(in crate::orchestrator) async fn run_turns(
    exchange: &Exchange<'_>,
    sessions: &mut ExchangeSessions<'_>,
    transcript: &mut Vec<String>,
) -> Result<ExchangeOutcome, FlowError> {
    let mut turns = TurnLoop::new(exchange, sessions, transcript);
    loop {
        if let Some(outcome) = turns.play_turn().await? {
            let serial_worker = (outcome == TaskOutcome::Finished
                && !turns.turn.requesters.is_empty()
                && turns.turn.speaker != exchange.key.agent)
                .then(|| turns.turn.speaker.clone());
            return Ok(ExchangeOutcome { outcome, serial_worker });
        }
    }
}

// Estado da troca entre turnos; cada fase devolve `Some` para encerrar a troca ou `None` para seguir com `turn`.
pub(super) struct TurnLoop<'a, 's> {
    pub(super) exchange: &'a Exchange<'a>,
    pub(super) sessions: &'a mut ExchangeSessions<'s>,
    pub(super) transcript: &'a mut Vec<String>,
    pub(super) waiters: TurnWaitersGuard<'a>,
    continuation_guard: ContinuationGuard<'a>,
    continuation: PlanContinuation,
    pub(super) turn: Turn,
    pub(super) counters: Counters,
    pub(super) locale: Locale,
    has_mcp_server: bool,
    pub(super) chain_verified: bool,
    pub(super) chain_changed_project: bool,
    // Um lote é a entrega de trabalho até o próximo fim de cadeia; só ele exige revisão, e cada lote novo volta a exigi-la.
    pub(super) lote_open: bool,
    pub(super) rejections: u32,
    pub(super) question_round_asked: bool,
    pub(super) advisor_review_rounds: u32,
    pub(super) advisor_last_feedback: Option<String>,
}

impl<'a, 's> TurnLoop<'a, 's> {
    fn new(
        exchange: &'a Exchange<'a>,
        sessions: &'a mut ExchangeSessions<'s>,
        transcript: &'a mut Vec<String>,
    ) -> Self {
        let Exchange { app, state, key, definition, .. } = exchange;
        let waiters = TurnWaitersGuard { state, key };
        let continuation_guard = ContinuationGuard::register(&state.continuations, key);
        let locale = crate::i18n::locale_from_app(app);
        let continuation = PlanContinuation::new(load_continuation_config(app), locale);
        Self {
            turn: Turn::first(definition, &key.agent, exchange.request, locale),
            counters: Counters::new(definition.kind, &key.agent),
            has_mcp_server: app.state::<McpState>().server().is_some(),
            exchange,
            sessions,
            transcript,
            waiters,
            continuation_guard,
            continuation,
            locale,
            chain_verified: false,
            chain_changed_project: false,
            lote_open: false,
            rejections: 0,
            question_round_asked: false,
            advisor_review_rounds: 0,
            advisor_last_feedback: None,
        }
    }

    pub(super) fn project_id(&self) -> i64 {
        self.exchange.key.project_id
    }

    async fn play_turn(&mut self) -> Result<Option<TaskOutcome>, FlowError> {
        if let Some(outcome) = self.stop_before_turn()? {
            return Ok(Some(outcome));
        }
        let tool_mode = self.tool_mode();
        let prompts = self.prompts(tool_mode)?;
        let started = Instant::now();
        let step = match ask_step(self.exchange, self.sessions, &self.turn.speaker, &prompts).await {
            Ok(step) => step,
            Err(error) => return self.recover_failed_turn(error).map(|()| None),
        };
        let read = self.absorb(step, started, tool_mode != ToolPromptMode::None)?;
        self.handle_reply(read).await
    }

    fn stop_before_turn(&mut self) -> Result<Option<TaskOutcome>, FlowError> {
        let exchange = self.exchange;
        let project_id = self.project_id();
        if super::super::runs::is_agent_paused(exchange.app, project_id, &self.turn.speaker) {
            emit_state(exchange.app, project_id, self.turn.speaker.clone(), AgentState::Idle, exchange.item_id)?;
            return Ok(Some(TaskOutcome::Paused));
        }
        let Some(motive) = policy::task_limit_reached(exchange.orchestration, &self.counters.task) else {
            return Ok(None);
        };
        let speaker = self
            .counters
            .task
            .last_speaker()
            .cloned()
            .unwrap_or_else(|| exchange.key.agent.clone());
        let escalation = Turn::new(speaker, "", "", self.turn.requesters.clone());
        escalate_limit(exchange, self.transcript, &escalation, motive, String::new(), Attachments::default()).map(Some)
    }

    fn tool_mode(&self) -> ToolPromptMode {
        if !self.has_mcp_server {
            return ToolPromptMode::None;
        }
        let exchange = self.exchange;
        let transport = super::super::fallback::effective_tool_transport_for(
            exchange.app,
            exchange.state,
            exchange.team,
            &self.turn.speaker,
            Some(exchange.project.mode),
        );
        match transport {
            ToolTransport::McpNative => ToolPromptMode::Mcp,
            ToolTransport::VokiaCli if super::super::adapters::resolve_vokia_cli_path().is_some() => {
                ToolPromptMode::VokiaCli
            }
            ToolTransport::VokiaCli | ToolTransport::None => ToolPromptMode::None,
        }
    }

    fn prompts(&self, tool_mode: ToolPromptMode) -> Result<StepPrompts, FlowError> {
        let exchange = self.exchange;
        let project_id = self.project_id();
        let card = exchange.card_context();
        let (opening_note, follow_up_note) =
            super::super::plan_approval::mode_notes(exchange.app, &exchange.origin(), tool_mode, self.locale);
        let prompts = with_cache(exchange.state, project_id, |cache| {
            Ok(StepPrompts::build(
                cache,
                exchange.definition,
                &self.turn.speaker,
                &self.turn.instruction(self.locale),
                tool_mode,
                card.as_deref(),
                self.locale,
            ))
        })?
        .with_mode_notes(opening_note, follow_up_note)
        .with_current_card(exchange.current_card_pointer().as_deref());
        super::super::emit::set_agent_channel(exchange.app, project_id, &self.turn.speaker, exchange.item_id, exchange.channel_id);
        Ok(prompts)
    }

    fn recover_failed_turn(&mut self, error: FlowError) -> Result<(), FlowError> {
        let failure = classify_turn_failure(&error);
        if matches!(failure, TurnFailureKind::Compaction | TurnFailureKind::ProviderExit) {
            let input = self.recovery_input(failure);
            if self.try_continue(&input)? {
                return Ok(());
            }
        }
        if error.is_limit() || error.is_cli_failure() {
            let _ = super::super::emit::emit_error_message(
                self.exchange.app,
                self.project_id(),
                Speaker::from(self.turn.speaker.clone()),
                self.exchange.scope(),
                &error.user_message_in(self.locale),
            );
        }
        Err(error)
    }

    fn recovery_input(&self, failure: TurnFailureKind) -> TurnEndInput {
        let exchange = self.exchange;
        let project_id = self.project_id();
        let speaker = &self.turn.speaker;
        TurnEndInput {
            reply_text: String::new(),
            turn_plan: exchange
                .state
                .turn_plans
                .get(speaker, Some(project_id), exchange.item_id)
                .map(|snap| snap.plan),
            executed_action_tool: false,
            has_pending_human_decision: has_pending_decision_for(exchange.state, project_id, speaker),
            usage_limit_paused: speaker_usage_limit_paused(exchange, speaker, None, None),
            cancelled: self.cancelled(),
            pending_verification_items: Vec::new(),
            has_verification_evidence: self.chain_verified,
            changed_project: self.chain_changed_project,
            is_leader: false,
            has_pending_plan_criteria: false,
            awaiting_plan_approval: false,
            plan_unsaved: false,
            blocked_by_card_column: false,
            compaction_failed: failure == TurnFailureKind::Compaction,
            provider_exited_abruptly: failure == TurnFailureKind::ProviderExit,
            work_steps_blocks: load_recent_work_steps_for(exchange.app, project_id, speaker, exchange.item_id),
        }
    }

    pub(super) fn cancelled(&self) -> bool {
        let exchange = self.exchange;
        self.continuation_guard.is_cancelled()
            || super::super::runs::is_agent_paused(exchange.app, self.project_id(), &self.turn.speaker)
            || has_pending_queued_job(exchange.state, &exchange.key)
    }

    // Continuação automática: o mesmo agente recebe o prompt de retomada como novo turno.
    pub(super) fn try_continue(&mut self, input: &TurnEndInput) -> Result<bool, FlowError> {
        let ContinuationDecision::Continue {
            trigger,
            attempt,
            max_attempts,
            prompt,
            marker,
        } = self.continuation.consider(input)
        else {
            return Ok(false);
        };
        emit_turn_continuation(self.exchange, &self.turn.speaker, trigger, attempt, max_attempts, &marker)?;
        self.turn = Turn::new(self.turn.speaker.clone(), &prompt, &prompt, self.turn.requesters.clone());
        Ok(true)
    }

    pub(super) async fn settle(&mut self, trigger: Trigger) -> Result<Option<TaskOutcome>, FlowError> {
        match resolve(self.exchange, self.transcript, &mut self.counters, &self.turn.speaker, trigger).await? {
            Step::Continue(next) => {
                self.turn = next;
                Ok(None)
            }
            Step::End(outcome) => Ok(Some(outcome)),
        }
    }
}
