use crate::events::{AgentState, DecisionKind};
use crate::mcp::SlotDecision;
use crate::orchestration::policy;
use crate::task::TaskOutcome;

use super::decisions::raise_decision;
use super::human_wait::human_wait_decision;
use super::gates::{card_continuation_gates, has_open_plan_criteria, has_pending_decision_for, is_turn_leader, load_pending_verification_items, plan_claimed_but_unsaved, speaker_usage_limit_paused};
use super::super::advisor::{self, DelegationReviewInput, DelegationReviewOutcome};
use super::super::continuation::{is_waiting_for_human, TurnEndInput};
use super::super::emit::emit_state;
use super::super::error::FlowError;
use super::super::flow::mark_flow_end;
use super::super::goal::Trigger;
use super::turn::{Attachments, Turn};
use super::turn_loop::TurnLoop;
use super::turn_reply::TurnEndFacts;

impl TurnLoop<'_, '_> {
    pub(super) async fn end_chain(
        &mut self,
        visible: &str,
        end: TurnEndFacts,
        line_item: Option<&str>,
    ) -> Result<Option<TaskOutcome>, FlowError> {
        let activity_summary = end.activity_summary.clone();
        let input = self.chain_end_input(visible, end);
        if self.try_continue(&input)? {
            return Ok(None);
        }
        if self.maybe_review_delegation(visible, activity_summary.as_deref(), line_item).await {
            return Ok(None);
        }
        if let Some(decision) = self.chain_end_decision(visible, line_item)? {
            let outcome = raise_decision(self.exchange, self.transcript, &self.turn, decision, String::new(), Attachments::default())?;
            return Ok(Some(outcome));
        }
        self.waiters.set(&[]);
        for requester in &self.turn.requesters {
            emit_state(self.exchange.app, self.project_id(), requester.clone(), AgentState::Idle, self.exchange.item_id)?;
        }
        self.settle(Trigger::EndOfChain).await
    }

    // Se o turno concluiu uma delegação síncrona, o Advisor revisa a entrega e pode devolvê-la ao mesmo agente
    // para correção antes de encerrar a cadeia.
    async fn maybe_review_delegation(
        &mut self,
        visible: &str,
        activity_summary: Option<&str>,
        line_item: Option<&str>,
    ) -> bool {
        let Some(requester) = self.turn.requesters.last().cloned() else {
            return false;
        };
        if visible.trim().is_empty()
            || has_pending_decision_for(self.exchange.state, self.project_id(), &self.turn.speaker)
        {
            return false;
        }
        let max_rounds = advisor::max_review_rounds_for(self.exchange.app, self.project_id());
        if self.advisor_review_rounds >= max_rounds {
            return false;
        }
        let requester_name = self.exchange.team.name_of(&requester);
        let agent_name = self.exchange.team.name_of(&self.turn.speaker);
        let round = self.advisor_review_rounds + 1;
        let outcome = advisor::review_delegation(
            self.exchange.app,
            &DelegationReviewInput {
                project_id: self.project_id(),
                requester_name,
                agent: &self.turn.speaker,
                agent_name,
                item_id: line_item.or(self.exchange.item_id),
                channel_id: self.exchange.channel_id,
                request: &self.turn.received,
                delivery: visible,
                activity_summary,
                working_dir: Some(self.exchange.project.dir),
                round,
                max_rounds,
                previous_feedback: self.advisor_last_feedback.as_deref(),
            },
        )
        .await;
        match outcome {
            Some(DelegationReviewOutcome::NeedsFix { feedback, .. }) => {
                self.advisor_review_rounds = round;
                self.advisor_last_feedback = Some(feedback.clone());
                let revision = advisor::build_revision_prompt(
                    self.locale,
                    requester_name,
                    &feedback,
                    round,
                    max_rounds,
                );
                self.turn = Turn::new(
                    self.turn.speaker.clone(),
                    &revision,
                    &self.turn.received,
                    self.turn.requesters.clone(),
                );
                true
            }
            Some(DelegationReviewOutcome::Approved { .. }) | None => {
                self.advisor_review_rounds = 0;
                self.advisor_last_feedback = None;
                false
            }
        }
    }

    fn chain_end_input(&self, visible: &str, end: TurnEndFacts) -> TurnEndInput {
        let exchange = self.exchange;
        let project_id = self.project_id();
        let speaker = &self.turn.speaker;
        let turn_plan = end.plan.or_else(|| {
            exchange
                .state
                .turn_plans
                .get(speaker, Some(project_id), exchange.item_id)
                .map(|snap| snap.plan)
        });
        let (awaiting_plan_approval, blocked_by_card_column) = card_continuation_gates(exchange, visible);
        TurnEndInput {
            reply_text: visible.to_string(),
            turn_plan,
            executed_action_tool: end.executed_action,
            has_pending_human_decision: has_pending_decision_for(exchange.state, project_id, speaker),
            usage_limit_paused: speaker_usage_limit_paused(exchange, speaker, end.provider.as_deref(), end.model.as_deref()),
            cancelled: self.cancelled(),
            pending_verification_items: load_pending_verification_items(exchange),
            has_verification_evidence: self.chain_verified,
            changed_project: self.chain_changed_project,
            is_leader: is_turn_leader(exchange, speaker),
            has_pending_plan_criteria: has_open_plan_criteria(exchange),
            awaiting_plan_approval,
            plan_unsaved: plan_claimed_but_unsaved(exchange, visible),
            blocked_by_card_column,
            compaction_failed: false,
            provider_exited_abruptly: false,
            work_steps_blocks: Vec::new(),
        }
    }

    // Chegar ao fim do fluxo com card vai para a validação final (quando o último ramo termina); a revisão
    // de lote só vale para o que não tem card.
    fn chain_end_decision(&mut self, visible: &str, line_item: Option<&str>) -> Result<Option<SlotDecision>, FlowError> {
        let exchange = self.exchange;
        let speaker = &self.turn.speaker;
        let lote_delivered = std::mem::take(&mut self.lote_open);
        let ends_flow = match line_item {
            Some(item) if policy::reaches_flow_end(exchange.orchestration, speaker) => {
                mark_flow_end(exchange.state, self.project_id(), item, speaker)?;
                true
            }
            _ => false,
        };
        let review = (lote_delivered && !ends_flow)
            .then(|| policy::chain_review(exchange.orchestration, exchange.team, speaker))
            .flatten();
        if let Some(review) = review {
            return Ok(Some(SlotDecision {
                kind: DecisionKind::Revisao,
                title: review.title.to_string(),
                detail: review.detail,
                options: Vec::new(),
                questions: Vec::new(),
            }));
        }
        Ok(self.human_wait_decision(visible))
    }

    // Resposta que espera o usuário sem abrir decisão vira uma, para a troca não terminar em silêncio.
    fn human_wait_decision(&self, visible: &str) -> Option<SlotDecision> {
        let waits = !has_pending_decision_for(self.exchange.state, self.project_id(), &self.turn.speaker)
            && !crate::plan_proposal::contains_plan_ready(visible)
            && is_waiting_for_human(visible);
        waits
            .then(|| human_wait_decision(visible, self.locale))
            .filter(|decision| decision.kind != DecisionKind::Aprovacao || !self.exchange.awaits_plan_approval())
    }
}
