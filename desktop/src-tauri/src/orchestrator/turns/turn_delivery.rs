use crate::agents::Agent;
use crate::events::{AgentState, GoalState, Speaker};
use crate::mcp::{is_consult_kind, SlotDecision};
use crate::orchestration::policy;
use crate::orchestration::snapshot::{placement_of, ACTION_CONSULT};
use crate::state::{Batch, RequestContext};
use crate::task::TaskOutcome;

use super::decisions::{escalate_limit, raise_decision};
use super::gates::with_cache;
use super::passages::{AsyncBranch, count_passage, dispatch_async_branch, record_passage};
use super::reporting::{conclude, report_task_result};
use super::super::emit::{emit_backlog_changed, emit_state, reconcile_waiting};
use super::super::error::FlowError;
use super::super::flow::{announce_batch, count_branch, dispatch_request, is_batch_open, open_batch, seal_batch};
use super::super::goal::{emit_goal, Trigger};
use super::super::loop_guard::{
    idle_limit_message, pass_limit_message, LOOP_MESSAGE, LOOP_REPEAT_LIMIT, PASS_REPEAT_LIMIT, SEM_AVANCO_LIMIT,
};
use super::turn::{Attachments, Branch, Turn, feed_text, final_recipient, next_turn, say, with_confirmations};
use super::turn_loop::TurnLoop;
use super::turn_reply::ReadTurn;
use super::turn_routing::Routed;

impl TurnLoop<'_, '_> {
    pub(super) async fn handle_reply(&mut self, mut read: ReadTurn) -> Result<Option<TaskOutcome>, FlowError> {
        if let Some(decision) = read.raised.take() {
            return self.raise_with_delegations(decision, read).await;
        }
        let routed = self.route(&mut read)?;
        if !read.rejected.is_empty() {
            return self.reject(&mut read).await;
        }
        self.rejections = 0;
        self.deliver(read, routed).await
    }

    // Pergunta e delegação no mesmo turno valem as duas: a delegação segue como pedido comum (mesma política do
    // mapa) e só a decisão espera o usuário. Recusa da delegação volta ao agente em vez de sumir com ela.
    async fn raise_with_delegations(&mut self, decision: SlotDecision, mut read: ReadTurn) -> Result<Option<TaskOutcome>, FlowError> {
        let routed = self.route(&mut read)?;
        if !read.rejected.is_empty() {
            return self.reject(&mut read).await;
        }
        self.rejections = 0;
        let Routed { notices, serial, mut parallel, escalation } = routed;
        parallel.extend(serial);
        self.send_notices(notices, &read.attachments)?;
        if !parallel.is_empty() {
            self.counters.promote();
            let line_item = self.exchange.item_id.map(str::to_string);
            self.fan_out(parallel, line_item.as_deref(), false, None, &mut read.attachments)?;
        }
        if let Some(motive) = escalation {
            let attachments = read.attachments.take();
            return escalate_limit(self.exchange, self.transcript, &self.turn, motive, read.visible, attachments).map(Some);
        }
        let shown = Some(read.visible.clone()).filter(|shown| !shown.is_empty());
        let shown = with_confirmations(shown, &read.confirmations).unwrap_or_default();
        let attachments = read.attachments.take();
        raise_decision(self.exchange, self.transcript, &self.turn, decision, shown, attachments).map(Some)
    }

    async fn deliver(&mut self, read: ReadTurn, routed: Routed) -> Result<Option<TaskOutcome>, FlowError> {
        let exchange = self.exchange;
        let ReadTurn { visible, mut attachments, mut confirmations, cards, advanced, accepted, end, .. } = read;
        let Routed { notices, serial, parallel, escalation } = routed;
        self.send_notices(notices, &attachments)?;
        confirmations.extend(cards.confirmations);
        for helper in serial.iter().chain(parallel.iter()).map(|branch| &branch.to) {
            self.counters.act(helper);
        }
        // Só repassar uma pergunta não a torna trabalho: quem recebe promove o pedido se de fato fizer algo.
        if cards.changed || !confirmations.is_empty() || advanced {
            self.counters.promote();
        }
        let feed = with_confirmations(feed_text(&visible, &accepted), &confirmations);
        if self.task_stop_reached()? {
            return self.finish(feed.as_deref(), attachments, cards.changed).map(Some);
        }
        let line_item = serial
            .as_ref()
            .and_then(|branch| branch.intent.item_id.clone())
            .or_else(|| exchange.item_id.map(str::to_string));
        if !parallel.is_empty() {
            let leader_waits = serial.is_none();
            if let Some(outcome) = self.fan_out(parallel, line_item.as_deref(), leader_waits, feed.as_deref(), &mut attachments)? {
                return Ok(Some(outcome));
            }
        }
        if let Some(motive) = escalation {
            return escalate_limit(exchange, self.transcript, &self.turn, motive, visible, attachments.take()).map(Some);
        }
        self.counters.goal.register_turn(advanced);
        let delegation = serial.as_ref().map(|branch| (branch.to.clone(), branch.request.clone()));
        let next = next_turn(exchange.definition, &self.turn, feed.as_deref().unwrap_or_default(), delegation.as_ref(), self.locale);
        let to = final_recipient(exchange.definition, &self.turn, next.as_ref(), exchange.reply_to);
        if let Some(text) = &feed {
            say(exchange, self.transcript, &self.turn.speaker, to, text, exchange.item_id, attachments.take())?;
        }
        if cards.changed {
            emit_backlog_changed(exchange.app, self.project_id())?;
        }
        match next {
            Some(next) => self.pass_turn(next, serial, advanced, attachments, line_item.as_deref()).await,
            None => self.end_chain(&visible, end, line_item.as_deref()).await,
        }
    }

    fn task_stop_reached(&self) -> Result<bool, FlowError> {
        let definition = self.exchange.definition;
        with_cache(self.exchange.state, self.project_id(), |cache| {
            Ok(definition.stop.as_ref().is_some_and(|stop| stop.reached(cache)))
        })
    }

    fn finish(&mut self, feed: Option<&str>, attachments: Attachments, cards_changed: bool) -> Result<TaskOutcome, FlowError> {
        let exchange = self.exchange;
        let project_id = self.project_id();
        if let Some(text) = feed {
            say(exchange, self.transcript, &self.turn.speaker, Speaker::User, text, exchange.item_id, attachments)?;
        }
        if cards_changed {
            emit_backlog_changed(exchange.app, project_id)?;
        }
        emit_goal(
            exchange.app,
            project_id,
            &exchange.definition.objetivo,
            Some(GoalState::Atingido),
            "",
            self.counters.goal.checks(),
        )?;
        report_task_result(exchange, &self.counters, TaskOutcome::Finished)?;
        let message = crate::i18n::format(self.locale, "orchestrator.goal.taskFinished", &[("objective", &exchange.definition.objetivo)]);
        conclude(exchange, self.transcript, &self.turn.speaker, &message)?;
        Ok(TaskOutcome::Finished)
    }

    // Cada delegação em paralelo vai para a instância do helper (ou espera no teto); a delegação em série segue o caminho normal.
    fn fan_out(
        &mut self,
        parallel: Vec<Branch>,
        line_item: Option<&str>,
        leader_waits: bool,
        feed: Option<&str>,
        attachments: &mut Attachments,
    ) -> Result<Option<TaskOutcome>, FlowError> {
        let exchange = self.exchange;
        let (app, state) = (exchange.app, exchange.state);
        let project_id = self.project_id();
        for branch in &parallel {
            count_passage(&mut self.counters.task, &self.turn.speaker, &branch.to, &branch.passage);
        }
        let batch = open_batch(state, self.leader_batch(line_item))?;
        if super::super::runs::is_agent_paused(app, project_id, &self.turn.speaker) {
            seal_batch(app, state, batch);
            emit_state(app, project_id, self.turn.speaker.clone(), AgentState::Idle, exchange.item_id)?;
            return Ok(Some(TaskOutcome::Paused));
        }
        if let Err(error) = self.dispatch_branches(parallel, batch, attachments) {
            seal_batch(app, state, batch);
            return Err(error);
        }
        announce_batch(app, state, batch);
        seal_batch(app, state, batch);
        if !leader_waits {
            return Ok(None);
        }
        if let Some(text) = feed {
            say(exchange, self.transcript, &self.turn.speaker, Speaker::User, text, exchange.item_id, attachments.take())?;
        }
        if is_batch_open(state, batch) {
            emit_state(app, project_id, self.turn.speaker.clone(), AgentState::Waiting, exchange.item_id)?;
        } else {
            reconcile_waiting(app, state, project_id);
        }
        Ok(Some(TaskOutcome::Finished))
    }

    fn leader_batch(&self, line_item: Option<&str>) -> Batch {
        let exchange = self.exchange;
        Batch {
            project_id: self.project_id(),
            leader: self.turn.speaker.clone(),
            objective: exchange.definition.objetivo.clone(),
            variables: exchange.definition.variables.clone(),
            channel_id: exchange.channel_id,
            item_id: line_item.map(str::to_string),
            // Contagem do próprio líder enquanto despacha: uma troca que termina cedo não dispara a junção.
            pending: 1,
            results: Vec::new(),
            usages: Vec::new(),
            activities: Vec::new(),
            dispatched: Vec::new(),
            started: Vec::new(),
            returned: Vec::new(),
            counters: self.counters.task.clone(),
            returns_to: exchange.reply_to.filter(|_| exchange.awaits_return).cloned(),
        }
    }

    fn dispatch_branches(&mut self, parallel: Vec<Branch>, batch: u64, attachments: &Attachments) -> Result<(), FlowError> {
        let exchange = self.exchange;
        let (app, state) = (exchange.app, exchange.state);
        let project_id = self.project_id();
        let snapshot = exchange.orchestration;
        let max_parallel = super::super::economy::max_parallel_of(state, snapshot);
        for Branch { to: helper, request, passage, intent } in parallel {
            let branch_item = intent.item_id.as_deref().or(exchange.item_id);
            record_passage(
                app,
                exchange.run_id,
                project_id,
                branch_item,
                exchange.channel_id,
                None,
                &self.turn.speaker,
                &helper,
                &passage,
                Some(&request),
            )?;
            let max_instances = snapshot
                .and_then(|snapshot| placement_of(snapshot, &helper))
                .map_or(1, |placement| state.economy.max_instances_of(placement.max_instances));
            let mut context = RequestContext::new(exchange.run_id, branch_item.map(str::to_string), exchange.channel_id);
            context.batch = Some(batch);
            context.ping_seconds = intent.ping_seconds;
            count_branch(state, project_id, branch_item)?;
            dispatch_request(app, state, project_id, &helper, &request, context, max_instances, max_parallel)?;
            say(
                exchange,
                self.transcript,
                &self.turn.speaker,
                Speaker::from(helper.clone()),
                &request,
                branch_item,
                attachments.usage_only(),
            )?;
        }
        Ok(())
    }

    async fn pass_turn(
        &mut self,
        next: Turn,
        serial: Option<Branch>,
        advanced: bool,
        attachments: Attachments,
        line_item: Option<&str>,
    ) -> Result<Option<TaskOutcome>, FlowError> {
        let speaker = self.turn.speaker.clone();
        let pair_repeats = if advanced {
            self.counters.passes.reset();
            0
        } else {
            self.counters.passes.register(&speaker, &next.speaker)
        };
        let loop_repeats = self.counters.loop_guard.register(next.speaker.clone(), &next.received);
        if let Some(trigger) = self.stall_trigger(&next, pair_repeats, loop_repeats) {
            return self.settle(trigger).await;
        }
        if let Some(branch) = &serial {
            if let Some(outcome) = self.hand_to_helper(branch, attachments, line_item)? {
                return Ok(Some(outcome));
            }
        }
        let speaker_state = if serial.is_some() {
            AgentState::Waiting
        } else {
            AgentState::Idle
        };
        emit_state(self.exchange.app, self.project_id(), speaker.clone(), speaker_state, self.exchange.item_id)?;
        if !advanced {
            self.sessions.review(&speaker, self.counters.passes.by_speaker(&speaker), 0).await;
        }
        self.sessions.review(&next.speaker, 0, loop_repeats).await;
        self.waiters.set(&next.requesters);
        self.advisor_review_rounds = 0;
        self.advisor_last_feedback = None;
        self.turn = next;
        Ok(None)
    }

    fn stall_trigger(&self, next: &Turn, pair_repeats: u32, loop_repeats: u32) -> Option<Trigger> {
        let exchange = self.exchange;
        let speaker = &self.turn.speaker;
        if pair_repeats >= PASS_REPEAT_LIMIT {
            return Some(Trigger::Stall {
                state: GoalState::Repetindo,
                message: pass_limit_message(&self.counters.passes, speaker, &next.speaker, exchange.team),
            });
        }
        if loop_repeats >= LOOP_REPEAT_LIMIT {
            return Some(Trigger::Stall {
                state: GoalState::Repetindo,
                message: LOOP_MESSAGE.to_string(),
            });
        }
        if !exchange.definition.variables.is_empty() && self.counters.goal.idle_turns() >= SEM_AVANCO_LIMIT {
            return Some(Trigger::Stall {
                state: GoalState::SemAvanco,
                message: idle_limit_message(self.counters.goal.last_advance_step(), speaker, &next.speaker, exchange.team),
            });
        }
        None
    }

    fn hand_to_helper(&mut self, branch: &Branch, attachments: Attachments, line_item: Option<&str>) -> Result<Option<TaskOutcome>, FlowError> {
        let exchange = self.exchange;
        let project_id = self.project_id();
        let speaker = self.turn.speaker.clone();
        let Branch { to: helper, request, passage, intent } = branch;
        if let Some(motive) = policy::task_limit_reached(exchange.orchestration, &self.counters.task) {
            let escalation = Turn::new(speaker, "", "", self.turn.requesters.clone());
            return escalate_limit(exchange, self.transcript, &escalation, motive, String::new(), Attachments::default()).map(Some);
        }
        say(exchange, self.transcript, &speaker, Speaker::from(helper.clone()), request, line_item, attachments)?;
        // Consulta não é entrega de etapa: não abre lote nem muda a revisão do fim da cadeia.
        self.lote_open |= passage.action != ACTION_CONSULT;
        count_passage(&mut self.counters.task, &speaker, helper, passage);
        let target_item = intent.item_id.as_deref().or(exchange.item_id);
        record_passage(
            exchange.app,
            exchange.run_id,
            project_id,
            target_item,
            exchange.channel_id,
            intent.event.as_deref(),
            &speaker,
            helper,
            passage,
            Some(request),
        )?;
        // O Ember só orquestra: despacha o líder e fica livre, quem espera o ajudante é o líder.
        let orchestrator_hands_off = speaker == Agent::ember();
        if !passage.asynchronous && !orchestrator_hands_off {
            return Ok(None);
        }
        let async_item = intent.item_id.as_deref().or(line_item);
        // Consultar dentro do próprio card não é passar o trabalho: quem pediu ainda precisa concluir com o resultado.
        let awaits_return = exchange.item_id.is_some() && async_item == exchange.item_id && is_consult_kind(intent.kind.as_deref());
        dispatch_async_branch(
            exchange,
            AsyncBranch {
                item_id: async_item,
                helper,
                request,
                ping_seconds: intent.ping_seconds,
                reply_to: speaker.clone(),
                full_flow: orchestrator_hands_off,
                awaits_return,
            },
        )?;
        emit_state(exchange.app, project_id, speaker, AgentState::Idle, exchange.item_id)?;
        Ok(Some(TaskOutcome::Finished))
    }
}
