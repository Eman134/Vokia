use tauri::AppHandle;

use crate::agents::Agent;
use crate::events::{AgentState, DecisionKind, Speaker};
use crate::mcp::SlotDecision;
use crate::orchestration::policy::{self};
use crate::orchestration::stages::STAGE_WAITING;
use crate::state::{AppState, PendingDecision};
use crate::task::TaskOutcome;

use super::exchange::Exchange;
use super::super::emit::{
    emit, emit_state,
};
use super::super::error::FlowError;
use super::super::flow::set_stage_state;
use super::turn::{Attachments, Turn, say};

// Quem decide fica Waiting até a resposta virar um novo pedido; quem delegou a ele volta a Idle.
// Grava a decisão (sobrevive ao fechamento do app), guarda em memória e avisa a tela; a resposta volta pelo pedido salvo aqui.
pub(in crate::orchestrator) fn open_decision(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    project_id: i64,
    item_id: Option<&str>,
    request: &str,
    decision: SlotDecision,
) -> Result<(), FlowError> {
    open_decision_returning_id(app, state, agent, project_id, item_id, request, decision)
        .map(|_| ())
}

pub(in crate::orchestrator) fn open_decision_returning_id(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    project_id: i64,
    item_id: Option<&str>,
    request: &str,
    decision: SlotDecision,
) -> Result<u64, FlowError> {
    let channel_id = super::super::emit::agent_channel(app, project_id, agent, item_id);
    let pending = PendingDecision {
        agent: agent.clone(),
        project_id,
        kind: decision.kind,
        title: decision.title,
        detail: decision.detail,
        request: request.to_string(),
        item_id: item_id.map(str::to_string),
        options: decision.options,
        questions: decision.questions,
        channel_id,
        room_id: None,
    };
    let id = super::super::decision_store::persist(app, &pending)?;
    let event = pending.event(id);
    let notice_agent = pending.agent.clone();
    let notice_title = pending.title.clone();
    state
        .decisions
        .lock()
        .map_err(|_| FlowError::DecisionsPoisoned)?
        .insert(id, pending);
    emit(app, event)?;
    crate::shell::notify_decision(app, &id.to_string(), notice_agent.as_str(), &notice_title);
    crate::shell::sync_user_attention(app, true);
    if let Some(item_id) = item_id {
        super::super::task_card::schedule_publish(app, project_id, item_id);
    }
    Ok(id)
}

pub(super) fn raise_decision(
    exchange: &Exchange<'_>,
    transcript: &mut Vec<String>,
    turn: &Turn,
    decision: SlotDecision,
    visible: String,
    attachments: Attachments,
) -> Result<TaskOutcome, FlowError> {
    let Exchange {
        app,
        state,
        request,
        item_id,
        key,
        ..
    } = exchange;
    let scope = exchange.scope();
    let project_id = key.project_id;
    let agent = turn.speaker.clone();
    // A pergunta sempre fica na conversa: sem texto visível, o título e o detalhe da decisão o substituem.
    let recorded = if visible.is_empty() { decision_text(&decision) } else { visible };
    say(exchange, transcript, &agent, Speaker::User, &recorded, *item_id, attachments)?;
    open_decision(
        app,
        state,
        &agent,
        project_id,
        *item_id,
        request,
        decision,
    )?;
    // Decisão aberta: a task espera o usuário, então não conta como parada.
    if let Some(item) = *item_id {
        set_stage_state(app, project_id, item, STAGE_WAITING)?;
    }
    if let Ok(mut flow) = state.flow.lock() {
        flow.turn_waiters.remove(key);
    }
    for requester in &turn.requesters {
        super::super::emit::set_agent_channel(app, project_id, requester, *item_id, scope.channel_id);
        emit_state(app, project_id, requester.clone(), AgentState::Idle, *item_id)?;
    }
    super::super::emit::set_agent_channel(app, project_id, &agent, *item_id, scope.channel_id);
    emit_state(app, project_id, agent, AgentState::Waiting, *item_id)?;
    Ok(TaskOutcome::Finished)
}

// Estouro de limite do mapa: sobe ao usuário em nome de quem falou, sem parar a tarefa com erro.
pub(super) fn escalate_limit(
    exchange: &Exchange<'_>,
    transcript: &mut Vec<String>,
    turn: &Turn,
    motive: String,
    visible: String,
    attachments: Attachments,
) -> Result<TaskOutcome, FlowError> {
    let decision = SlotDecision {
        kind: DecisionKind::Pergunta,
        title: policy::LIMIT_TITLE.to_string(),
        detail: motive,
        options: Vec::new(),
        questions: Vec::new(),
    };
    raise_decision(exchange, transcript, turn, decision, visible, attachments)
}

fn decision_text(decision: &SlotDecision) -> String {
    if decision.detail.trim().is_empty() {
        decision.title.clone()
    } else {
        format!("{}\n\n{}", decision.title, decision.detail)
    }
}
