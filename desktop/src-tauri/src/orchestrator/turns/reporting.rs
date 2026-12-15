use tauri::Manager;

use crate::agents::Agent;
use crate::db::{
    DbState, StoredTaskResult,
};
use crate::events::{AgentState, Speaker, VokiaEvent};
use crate::orchestration::stages::STAGE_DONE;
use crate::task::TaskOutcome;

use super::counters::Counters;
use super::exchange::Exchange;
use super::super::emit::{
    emit, emit_state, now_millis,
};
use super::super::error::FlowError;
use super::super::flow::set_stage_state;
use super::super::plan_stages::advance_plan;
use super::turn::{Attachments, say};

pub(super) fn compact_task_objective(raw: &str) -> String {
    let normalized = raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('>'))
        .collect::<Vec<_>>()
        .join(" ");
    let first_clause = normalized
        .split(['.', '!', '?', '\n'])
        .next()
        .unwrap_or(&normalized)
        .trim();
    let source = if first_clause.is_empty() {
        normalized.trim()
    } else {
        first_clause
    };
    const MAX_CHARS: usize = 64;
    if source.chars().count() <= MAX_CHARS {
        return source.to_string();
    }
    let mut clipped: String = source.chars().take(MAX_CHARS).collect();
    if let Some(last_space) = clipped.rfind(' ') {
        if last_space > MAX_CHARS / 2 {
            clipped.truncate(last_space);
        }
    }
    format!("{}…", clipped.trim_end())
}

// Cartão para o usuário: grava no histórico e avisa a tela. Os agentes são a origem, os participantes definidos e quem agiu.
pub(super) fn report_task_result(
    exchange: &Exchange<'_>,
    counters: &Counters,
    outcome: TaskOutcome,
) -> Result<(), FlowError> {
    let project_id = exchange.key.project_id;
    let mut agents = vec![exchange.key.agent.clone()];
    for agent in exchange.definition.participants.iter().chain(&counters.acted) {
        if !agents.contains(agent) {
            agents.push(agent.clone());
        }
    }
    let time = now_millis()?;
    let result = StoredTaskResult {
        objective: compact_task_objective(&exchange.definition.objetivo),
        concluded: outcome == TaskOutcome::Finished,
        turns: counters.task.turns(),
        agents,
    };
    if let Some(db) = exchange.app.state::<DbState>().db() {
        db.insert_task_result(
            project_id,
            Speaker::from(exchange.key.agent.clone()),
            time,
            exchange.channel_id,
            exchange.item_id,
            &result,
        )?;
        if let (true, Some(item)) = (result.concluded, exchange.item_id) {
            set_stage_state(exchange.app, project_id, item, STAGE_DONE)?;
            advance_plan(exchange.app, project_id, item)?;
        }
    }
    emit(
        exchange.app,
        VokiaEvent::TaskResult {
            project_id,
            objective: result.objective,
            concluded: result.concluded,
            turns: result.turns,
            agents: result.agents,
            time,
            channel_id: exchange.channel_id,
            item_id: exchange.item_id.map(str::to_string),
        },
    )
}

pub(super) fn conclude(
    exchange: &Exchange<'_>,
    transcript: &mut Vec<String>,
    speaker: &Agent,
    message: &str,
) -> Result<(), FlowError> {
    let project_id = exchange.key.project_id;
    emit_state(exchange.app, project_id, speaker.clone(), AgentState::Idle, exchange.item_id)?;
    say(
        exchange,
        transcript,
        &exchange.key.agent,
        Speaker::User,
        message,
        exchange.item_id,
        Attachments::default(),
    )
}
