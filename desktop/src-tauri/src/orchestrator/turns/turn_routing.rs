use crate::agents::Agent;
use crate::events::{GoalState, Speaker};
use crate::mcp::Delegation;
use crate::orchestration::policy::{self, Passage, Verdict};
use crate::task::TaskOutcome;

use super::passages::{briefed_text_delegation, edge_passages, skip_refusal};
use super::super::emit::{emit_feed_note_scoped, emit_message, now_millis};
use super::super::error::FlowError;
use super::super::flow::dispatch_notice;
use super::super::goal::Trigger;
use super::super::loop_guard::{rejection_message, REJECTION_LIMIT};
use super::super::prompts::rejection_attempts_left;
use super::turn::{Branch, next_turn, resolve_delegations, say, with_confirmations, Attachments};
use super::turn_loop::TurnLoop;
use super::turn_reply::ReadTurn;

// Para onde o trabalho do turno vai depois das políticas do mapa.
#[derive(Default)]
pub(super) struct Routed {
    pub(super) notices: Vec<Delegation>,
    pub(super) serial: Option<Branch>,
    pub(super) parallel: Vec<Branch>,
    pub(super) escalation: Option<String>,
}

impl TurnLoop<'_, '_> {
    pub(super) fn route(&self, read: &mut ReadTurn) -> Result<Routed, FlowError> {
        let text_delegation = read
            .text_delegation
            .take()
            .map(|delegation| briefed_text_delegation(self.exchange, delegation));
        let (notices, work): (Vec<Delegation>, Vec<Delegation>) = resolve_delegations(
            std::mem::take(&mut read.delegations),
            text_delegation,
            self.exchange.definition.alternate,
        )
        .into_iter()
        .partition(|delegation| delegation.intent.notify);
        let mut routed = Routed {
            notices,
            ..Routed::default()
        };
        if !read.rejected.is_empty() {
            return Ok(routed);
        }
        let mut deliveries: Vec<Branch> = Vec::new();
        // Gateway paralelo: a delegação vira uma entrega a cada saída, no mesmo lote.
        let mut forks: Vec<Branch> = Vec::new();
        for delegation in work {
            self.check_delegation(delegation, read, &mut routed, &mut deliveries, &mut forks)?;
        }
        // Uma entrega em série segue o caminho normal; várias, ou uma bifurcação, viram lote paralelo.
        if forks.is_empty() && deliveries.len() == 1 {
            routed.serial = deliveries.pop();
        } else {
            routed.parallel = deliveries.into_iter().chain(forks).collect();
        }
        Ok(routed)
    }

    fn check_delegation(
        &self,
        Delegation { agent: helper, request, intent }: Delegation,
        read: &mut ReadTurn,
        routed: &mut Routed,
        deliveries: &mut Vec<Branch>,
        forks: &mut Vec<Branch>,
    ) -> Result<(), FlowError> {
        let exchange = self.exchange;
        let speaker = &self.turn.speaker;
        let line_item = intent.item_id.as_deref().or(exchange.item_id);
        let verdict = policy::check(
            exchange.orchestration,
            exchange.team,
            speaker,
            &helper,
            &self.counters.task,
            &edge_passages(exchange.app, self.project_id(), line_item, &self.counters.task),
            intent.event.as_deref(),
        );
        match verdict {
            Verdict::Deliver(found) => {
                if let Some(motive) = skip_refusal(exchange, speaker, line_item, &found) {
                    read.rejected.push(motive);
                    return Ok(());
                }
                let to = self.gateway_target(&found, &helper)?.unwrap_or(helper);
                deliveries.push(Branch { to, request, passage: found, intent });
            }
            Verdict::Fork(found) => {
                let refused = found
                    .iter()
                    .find_map(|branch| skip_refusal(exchange, speaker, line_item, branch));
                match refused {
                    Some(motive) => read.rejected.push(motive),
                    None => forks.extend(found.into_iter().filter_map(|branch| {
                        let to = branch.routed.as_ref()?.to.clone();
                        Some(Branch {
                            to,
                            request: request.clone(),
                            passage: branch,
                            intent: intent.clone(),
                        })
                    })),
                }
            }
            Verdict::Refuse(motive) => read.rejected.push(motive),
            Verdict::Escalate(motive) => routed.escalation = Some(motive),
        }
        Ok(())
    }

    // Gateway exclusivo: o evento escolhe o destino, e o que o agente citou não vale.
    fn gateway_target(&self, found: &Passage, helper: &Agent) -> Result<Option<Agent>, FlowError> {
        let exchange = self.exchange;
        let Some(routed) = found.routed.as_ref().filter(|routed| routed.to != *helper) else {
            return Ok(None);
        };
        let agent_name = exchange.team.name_of(&routed.to);
        let text = crate::i18n::format(
            self.locale,
            "orchestrator.gatewayRouted",
            &[("agent", agent_name), ("event", &routed.event)],
        );
        emit_feed_note_scoped(
            exchange.app,
            self.project_id(),
            Speaker::from(self.turn.speaker.clone()),
            &text,
            now_millis()?,
            exchange.channel_id,
            exchange.item_id,
        )?;
        Ok(Some(routed.to.clone()))
    }

    pub(super) async fn reject(&mut self, read: &mut ReadTurn) -> Result<Option<TaskOutcome>, FlowError> {
        let exchange = self.exchange;
        let shown = with_confirmations(
            (!read.visible.is_empty()).then(|| read.visible.clone()),
            &read.confirmations,
        );
        if let Some(shown) = shown {
            let to = next_turn(exchange.definition, &self.turn, &read.visible, None, self.locale)
                .map_or(Speaker::User, |next| Speaker::from(next.speaker));
            emit_message(
                exchange.app,
                self.project_id(),
                Speaker::from(self.turn.speaker.clone()),
                to,
                &shown,
                exchange.scope(),
                read.attachments.activity.take(),
                None,
                read.attachments.usage.take(),
            )?;
        }
        self.rejections += 1;
        if self.rejections >= REJECTION_LIMIT {
            let trigger = Trigger::Stall {
                state: GoalState::SemAvanco,
                message: rejection_message(),
            };
            let outcome = self.settle(trigger).await?;
            if outcome.is_none() {
                self.rejections = 0;
            }
            return Ok(outcome);
        }
        self.sessions.review(&self.turn.speaker, self.rejections, 0).await;
        self.turn.rejection = Some(format!(
            "{}; {}",
            read.rejected.join("; "),
            rejection_attempts_left(REJECTION_LIMIT - self.rejections, self.locale)
        ));
        Ok(None)
    }

    pub(super) fn send_notices(&mut self, notices: Vec<Delegation>, attachments: &Attachments) -> Result<(), FlowError> {
        let exchange = self.exchange;
        for Delegation { agent, request, intent } in notices {
            let notice_item = intent.item_id.as_deref().or(exchange.item_id);
            say(
                exchange,
                self.transcript,
                &self.turn.speaker,
                Speaker::from(agent.clone()),
                &request,
                notice_item,
                attachments.usage_only(),
            )?;
            dispatch_notice(
                exchange.app,
                exchange.state,
                exchange.orchestration,
                self.project_id(),
                &self.turn.speaker,
                &agent,
                &request,
                exchange.run_id,
                notice_item,
                exchange.channel_id,
            )?;
        }
        Ok(())
    }
}
