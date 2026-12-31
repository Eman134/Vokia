use tauri::{AppHandle, Manager};

use crate::agents::{Agent, Team};
use crate::db::DbState;
use crate::events::{AgentState, Speaker};
use crate::i18n::locale_from_app;
use crate::orchestration::snapshot::leader_of;
use crate::orchestrator::runs::is_agent_paused;
use crate::session_key::SessionKey;
use crate::state::{AppState, DeferredWake, RequestContext};

use super::batch_state::base_agent;
use super::branches::BranchOutcome;
use super::super::{handle_request_from, load_orchestration};

pub(in crate::orchestrator) fn resolve_card_leader(
    app: &AppHandle,
    team: &Team,
    project_id: i64,
    item_id: &str,
    reply_to: Option<&Agent>,
) -> Agent {
    if let Some(requester) = reply_to.filter(|agent| team.profile(&base_agent(agent)).is_some()) {
        return base_agent(requester);
    }
    if let Some(db) = app.state::<DbState>().db() {
        if let Ok(card) = db.read_card(project_id, item_id) {
            if let Some(owner) =
                Agent::from_stored(&card.who).filter(|agent| team.profile(agent).is_some())
            {
                return owner;
            }
        }
    }
    load_orchestration(app)
        .ok()
        .flatten()
        .map_or_else(|| leader_of(None), |snapshot| leader_of(Some(&snapshot)))
}

pub(in crate::orchestrator) fn has_open_decision_for(
    state: &AppState,
    project_id: i64,
    leader: &Agent,
    item_id: Option<&str>,
) -> bool {
    let Ok(decisions) = state.decisions.lock() else {
        return true;
    };
    let leader_base = base_agent(leader);
    decisions.values().any(|decision| {
        decision.project_id == project_id
            && (base_agent(&decision.agent) == leader_base
                || item_id.is_some_and(|item| decision.item_id.as_deref() == Some(item)))
    })
}

pub(super) fn leader_is_busy_or_queued(
    state: &AppState,
    project_id: i64,
    leader: &Agent,
    allow_current_turn: bool,
) -> bool {
    let Ok(flow) = state.flow.lock() else {
        return true;
    };
    let leader_base = base_agent(leader);
    let has_queued = flow.pending.iter().any(|(key, queue)| {
        key.project_id == project_id
            && base_agent(&key.agent) == leader_base
            && !queue.is_empty()
    });
    if has_queued {
        return true;
    }
    if allow_current_turn {
        return false;
    }
    let is_active = |key: &SessionKey| {
        key.project_id == project_id
            && base_agent(&key.agent) == leader_base
            && flow.agent_states.get(&(project_id, key.agent.clone())) != Some(&AgentState::Waiting)
    };
    flow.pending.keys().any(is_active) || flow.running.keys().any(is_active)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn wake_leader_if_needed(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    leader: &Agent,
    from_agent: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
    text: String,
    allow_current_turn: bool,
) -> bool {
    let wake = DeferredWake {
        leader: leader.clone(),
        from_agent: from_agent.clone(),
        item_id: item_id.map(str::to_string),
        channel_id,
        text,
        feedback: false,
    };
    match wake_gate(app, state, project_id, leader, item_id, false) {
        WakeGate::Drop => false,
        WakeGate::Wake if !leader_is_busy_or_queued(state, project_id, leader, allow_current_turn) => {
            spawn_silent_requests(app, project_id, vec![wake]);
            true
        }
        WakeGate::Wake | WakeGate::Defer => {
            if let Ok(mut flow) = state.flow.lock() {
                flow.defer_wake(project_id, base_agent(leader), wake);
            }
            false
        }
    }
}

pub(super) enum WakeGate {
    Wake,
    // Líder pausado ou com decisão aberta: o aviso espera, não some.
    Defer,
    // Card concluído ou apagado, ou projeto removido: não há mais a quem o aviso sirva.
    Drop,
}

pub(super) fn wake_gate(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    leader: &Agent,
    item_id: Option<&str>,
    is_feedback: bool,
) -> WakeGate {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return WakeGate::Drop;
    };
    if let Some(item) = item_id {
        match db.read_card(project_id, item) {
            Ok(card) if card.column.as_deref() == Some("Done") => return WakeGate::Drop,
            Ok(card) if !is_feedback && card.column.as_deref() == Some("In review") => {
                return WakeGate::Drop;
            }
            Err(_) => return WakeGate::Drop,
            Ok(_) => {}
        }
    } else if db
        .list_projects()
        .map_or(true, |projects| !projects.iter().any(|p| p.id == project_id))
    {
        return WakeGate::Drop;
    }
    if is_agent_paused(app, project_id, leader) || has_open_decision_for(state, project_id, leader, item_id) {
        return WakeGate::Defer;
    }
    WakeGate::Wake
}

// Entrega os avisos adiados ao líder que ficou livre (turno acabou, despausou ou a decisão foi respondida).
pub(in crate::orchestrator) fn flush_deferred_wake(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    agent: &Agent,
) {
    let leader_base = base_agent(agent);
    let wakes = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        flow.deferred_wakes
            .remove(&(project_id, leader_base.clone()))
            .unwrap_or_default()
    };
    let mut ready = Vec::new();
    let mut still_waiting = Vec::new();
    for wake in wakes {
        match wake_gate(app, state, project_id, &wake.leader, wake.item_id.as_deref(), wake.feedback) {
            WakeGate::Wake => ready.push(wake),
            WakeGate::Defer => still_waiting.push(wake),
            WakeGate::Drop => {}
        }
    }
    if !still_waiting.is_empty() {
        if let Ok(mut flow) = state.flow.lock() {
            for wake in still_waiting {
                flow.defer_wake(project_id, leader_base.clone(), wake);
            }
        }
    }
    spawn_silent_requests(app, project_id, ready);
}

// Avisos do mesmo líder saem em ordem, numa só tarefa: o primeiro inicia o turno e os seguintes entram na fila.
pub(super) fn spawn_silent_requests(app: &AppHandle, project_id: i64, wakes: Vec<DeferredWake>) {
    if wakes.is_empty() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for wake in wakes {
            deliver_silent_request(
                &app,
                project_id,
                wake.leader,
                Speaker::from(wake.from_agent),
                wake.item_id,
                wake.channel_id,
                wake.text,
                wake.feedback,
            )
            .await;
        }
    });
}

// Pedido interno a um agente, sem gravar mensagem do usuário; agente ocupado recebe na fila.
#[allow(clippy::too_many_arguments)]
pub(super) async fn deliver_silent_request(
    app: &AppHandle,
    project_id: i64,
    recipient: Agent,
    from: Speaker,
    item_id: Option<String>,
    channel_id: Option<i64>,
    text: String,
    feedback: bool,
) {
    let state = app.state::<AppState>();
    let mut context = RequestContext::new(None, item_id, channel_id);
    context.silent = true;
    context.feedback = feedback;
    if crate::orchestrator::task_card::hold_if_paused(app, project_id, from.clone(), recipient.clone(), &text, &context) {
        return;
    }
    let _ = handle_request_from(app, &state, &text, from, recipient, project_id, context).await;
}

// Ao contrário do wake do líder, o retorno do aviso não é descartado com quem avisou ocupado: entra na fila dele.
// Mantém o item_id/channel_id de origem para a resposta ficar na thread/canal certos, com `feedback = true`
// (e `reply_to = None`) para não interferir em `open_branches` nem encerrar o card.
// Passa por `wake_gate` para descartar em card Done/apagado e adiar com remetente pausado ou decisão aberta.
pub(super) fn deliver_notice_feedback(
    app: &AppHandle,
    state: &AppState,
    team: &Team,
    key: &SessionKey,
    outcome: &BranchOutcome<'_>,
) {
    let Some(requester) = outcome.reply_to else {
        return;
    };
    let name = team.name_of(&base_agent(&key.agent)).to_string();
    let text = match (outcome.stopped.as_deref(), outcome.parallel_result.as_deref()) {
        (Some(reason), _) => crate::i18n::format(locale_from_app(app), "orchestrator.wake.noticeStopped", &[("agent", &name), ("reason", reason)]),
        (None, Some(result)) => crate::i18n::format(locale_from_app(app), "orchestrator.wake.noticeAnswered", &[("agent", &name), ("result", result)]),
        (None, None) => return,
    };
    let wake = DeferredWake {
        leader: requester.clone(),
        from_agent: key.agent.clone(),
        item_id: outcome.item_id.map(str::to_string),
        channel_id: outcome.channel_id,
        text,
        feedback: true,
    };
    match wake_gate(app, state, key.project_id, requester, outcome.item_id, true) {
        WakeGate::Drop => {}
        WakeGate::Defer => {
            if let Ok(mut flow) = state.flow.lock() {
                flow.defer_wake(key.project_id, base_agent(requester), wake);
            }
        }
        WakeGate::Wake => spawn_silent_requests(app, key.project_id, vec![wake]),
    }
}
