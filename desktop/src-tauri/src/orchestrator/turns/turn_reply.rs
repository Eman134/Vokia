use std::time::Instant;

use crate::agents::Agent;
use crate::claude::{ToolCategory, TurnActivity, TurnUsage};
use crate::mcp::{Delegation, ExchangeOutcome, SlotDecision};
use crate::orchestration::stages;
use crate::task::Change;

use super::passages::record_flow_judgment;
use super::super::agent_session::StepReply;
use super::super::continuation::{changed_project, executed_action_tool, has_verification_evidence};
use super::super::error::FlowError;
use super::super::text_fallback::{read_reply, AppliedCards, TextContext, TextReply};
use super::super::turn_plan::TurnPlan;
use super::telemetry::{record_turn_artifact_exchange, record_turn_usage, record_turn_work_steps};
use super::turn::Attachments;
use super::turn_loop::TurnLoop;

// O que a continuação automática precisa saber do turno quando a cadeia termina nele.
pub(super) struct TurnEndFacts {
    pub(super) executed_action: bool,
    pub(super) plan: Option<TurnPlan>,
    pub(super) provider: Option<String>,
    pub(super) model: Option<String>,
    pub(super) activity_summary: Option<String>,
}

impl TurnEndFacts {
    fn of(activity: Option<&TurnActivity>, usage: Option<&TurnUsage>) -> Self {
        Self {
            executed_action: executed_action_tool(activity),
            plan: activity.and_then(|act| act.plan.clone()),
            provider: usage.and_then(|u| u.provider.clone()),
            model: usage.and_then(|u| u.model.clone()),
            activity_summary: super::super::advisor::summarize_activity(activity),
        }
    }
}

pub(super) struct ReadTurn {
    pub(super) visible: String,
    pub(super) attachments: Attachments,
    pub(super) confirmations: Vec<String>,
    pub(super) raised: Option<SlotDecision>,
    pub(super) delegations: Vec<Delegation>,
    pub(super) text_delegation: Option<(Agent, String)>,
    pub(super) rejected: Vec<String>,
    pub(super) cards: AppliedCards,
    // Variável criada ou valor alterado, pela ferramenta ou pelo texto: o turno fez a tarefa andar.
    pub(super) advanced: bool,
    pub(super) accepted: Vec<Change>,
    pub(super) end: TurnEndFacts,
}

impl TurnLoop<'_, '_> {
    pub(super) fn absorb(&mut self, step: StepReply, started: Instant, with_tools: bool) -> Result<ReadTurn, FlowError> {
        let StepReply {
            text: reply,
            activity,
            published,
            mut usage,
            outcome,
        } = step;
        let speaker = self.turn.speaker.clone();
        self.record_telemetry(&speaker, started, activity.as_ref(), usage.as_mut());
        let end = TurnEndFacts::of(activity.as_ref(), usage.as_ref());
        self.counters.goal.record_tools(speaker.as_str(), end.activity_summary.as_deref());
        if has_verification_evidence(activity.as_ref()) {
            self.chain_verified = true;
        }
        self.chain_changed_project |= changed_project(activity.as_ref());
        self.counters.task.register_turn(&speaker);
        self.counters.act(&speaker);
        let ExchangeOutcome {
            confirmations,
            decision,
            proposal,
            delegations,
            variables,
        } = outcome;
        let (reply, missing_judgment) = self.take_judgment(&speaker, reply)?;
        let exchange = self.exchange;
        let TextReply {
            visible,
            decision: text_decision,
            delegation: text_delegation,
            applied,
            cards,
            mut rejected,
        } = read_reply(
            with_tools,
            &TextContext {
                app: exchange.app,
                state: exchange.state,
                project_id: self.project_id(),
                speaker: &speaker,
                item_id: exchange.item_id,
                team: exchange.team,
                user_request: exchange.user_request,
            },
            &reply,
        )?;
        record_turn_artifact_exchange(exchange, &speaker, started, &self.turn.received, &visible);
        if missing_judgment && text_decision.is_none() {
            rejected.push(
                crate::i18n::text(self.locale, "orchestrator.turnReply.invalidVerdictFormat")
                    .to_string(),
            );
        }
        let raised = decision.or(text_decision);
        let delegated = !delegations.is_empty() || text_delegation.is_some();
        if raised.is_none() {
            rejected.extend(self.question_round_refusal(&visible, with_tools, delegated));
        }
        // Decisão, proposta de card e ferramenta que escreve ou executa são trabalho, mesmo num pedido que parecia conversa.
        let worked = activity.as_ref().is_some_and(|activity| {
            activity.tools.iter().any(|tool| {
                matches!(tool.category, ToolCategory::Edit | ToolCategory::Command | ToolCategory::App)
            })
        });
        if raised.is_some() || proposal.is_some() || worked {
            self.counters.promote();
        }
        Ok(ReadTurn {
            visible,
            attachments: Attachments { activity: published, proposal, usage },
            confirmations,
            raised,
            delegations,
            text_delegation,
            rejected,
            cards,
            advanced: applied.created_variable
                || applied.changed_value
                || variables.created_variable
                || variables.changed_value,
            accepted: variables.accepted.into_iter().chain(applied.accepted).collect(),
            end,
        })
    }

    fn record_telemetry(&self, speaker: &Agent, started: Instant, activity: Option<&TurnActivity>, usage: Option<&mut TurnUsage>) {
        let exchange = self.exchange;
        let duration_ms = started.elapsed().as_millis() as u64;
        let provider = match usage {
            Some(turn_usage) => {
                turn_usage.duration_ms = Some(duration_ms);
                record_turn_usage(exchange, speaker, turn_usage, duration_ms);
                turn_usage.provider.clone()
            }
            None => None,
        };
        record_turn_work_steps(exchange, speaker, activity, provider.as_deref());
        super::super::memory_review::on_turn_completed_for_learning(exchange.app, self.project_id(), speaker, exchange.item_id);
    }

    // Líder com julgamento de fluxo ligado: a linha #fluxo grava o modo da task e não vai para a tela.
    fn take_judgment(&self, speaker: &Agent, reply: String) -> Result<(String, bool), FlowError> {
        let exchange = self.exchange;
        let judging = exchange
            .orchestration
            .is_some_and(|snapshot| stages::judging_team(snapshot, speaker).is_some());
        if !judging {
            return Ok((reply, false));
        }
        let judgment = stages::parse_judgment(&reply);
        let reply = stages::without_judgment_lines(&reply);
        let missing = judgment.is_none();
        if let (Some(judgment), Some(item)) = (judgment, exchange.item_id) {
            record_flow_judgment(exchange.app, self.project_id(), item, speaker, judgment.mode)?;
        }
        Ok((reply, missing))
    }
}
