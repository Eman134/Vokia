use crate::agents::Agent;
use crate::events::AgentState;
use crate::i18n::locale_from_app;
use crate::orchestration::counters::TaskCounters;
use crate::task::{TaskKind, TaskOutcome};

use super::exchange::Exchange;
use super::reporting::{conclude, report_task_result};
use super::super::emit::emit_state;
use super::super::error::FlowError;
use super::super::flow::stop_with_error;
use super::super::goal::{achieved_message, settle, GoalTracker, Settlement, Trigger};
use super::super::loop_guard::{
    LoopGuard, PassCounter,
};
use super::turn::{Turn, first_speaker};

#[derive(Default)]
pub(super) struct Counters {
    pub(super) passes: PassCounter,
    pub(super) loop_guard: LoopGuard,
    pub(super) goal: GoalTracker,
    pub(super) task: TaskCounters,
    // Nasce da definição e só sobe: um pedido que parecia conversa vira demanda quando o fluxo mostra trabalho.
    pub(super) kind: TaskKind,
    // Quem falou ou recebeu delegação na troca, sem repetir, para o cartão de conclusão.
    pub(super) acted: Vec<Agent>,
}

impl Counters {
    pub(super) fn new(kind: TaskKind, origin: &Agent) -> Self {
        Self {
            kind,
            acted: vec![origin.clone()],
            ..Self::default()
        }
    }

    pub(super) fn promote(&mut self) {
        self.kind = TaskKind::Demanda;
    }

    pub(super) fn act(&mut self, agent: &Agent) {
        if !self.acted.contains(agent) {
            self.acted.push(agent.clone());
        }
    }

    pub(super) fn reset_stalls(&mut self) {
        self.passes.reset();
        self.loop_guard = LoopGuard::default();
    }
}

pub(super) enum Step {
    Continue(Turn),
    End(TaskOutcome),
}

pub(super) async fn resolve(
    exchange: &Exchange<'_>,
    transcript: &mut Vec<String>,
    counters: &mut Counters,
    speaker: &Agent,
    trigger: Trigger,
) -> Result<Step, FlowError> {
    let Exchange {
        app,
        key,
        definition,
        ..
    } = exchange;
    let project_id = key.project_id;
    let origin = &key.agent;
    let settlement = settle(
        exchange,
        transcript.as_slice(),
        &mut counters.goal,
        &counters.passes,
        trigger,
    )
    .await?;
    Ok(match settlement {
        Settlement::Achieved { reason } => {
            let message = achieved_message(locale_from_app(app), &definition.objetivo, &reason);
            conclude(exchange, transcript, speaker, &message)?;
            report_task_result(exchange, counters, TaskOutcome::Finished)?;
            Step::End(TaskOutcome::Finished)
        }
        Settlement::Continue { instruction } => {
            counters.reset_stalls();
            let next = first_speaker(definition, origin);
            if next != *speaker {
                emit_state(app, project_id, speaker.clone(), AgentState::Idle, exchange.item_id)?;
            }
            Step::Continue(Turn::new(
                next,
                &instruction,
                &instruction,
                Vec::new(),
            ))
        }
        Settlement::Stalled { message } => {
            stop_with_error(app, project_id, message)?;
            report_task_result(exchange, counters, TaskOutcome::Stalled)?;
            Step::End(TaskOutcome::Stalled)
        }
        Settlement::Ended => {
            emit_state(app, project_id, speaker.clone(), AgentState::Idle, exchange.item_id)?;
            // Conversa simples termina só com a resposta do agente: sem cartão de conclusão.
            if counters.kind == TaskKind::Demanda {
                report_task_result(exchange, counters, TaskOutcome::Finished)?;
            }
            Step::End(TaskOutcome::Finished)
        }
    })
}
