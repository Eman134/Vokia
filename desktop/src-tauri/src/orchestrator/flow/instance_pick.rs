use tauri::AppHandle;

use crate::agents::{is_agent_or_replica, replica_of, Agent};
use crate::events::AgentState;
use crate::orchestration::instances;
use crate::orchestration::snapshot::placement_of;
use crate::session_key::SessionKey;
use crate::state::AppState;

use super::super::error::FlowError;
use super::super::steer_registry::same_conversation;
use super::lifecycle::load_orchestration;

const EMBER_MAX_INSTANCES: i64 = 3;

pub(super) fn pick_ember_instance(state: &AppState, project_id: i64) -> Agent {
    let Ok(flow) = state.flow.lock() else {
        return Agent::ember();
    };
    instances::pick(&Agent::ember(), EMBER_MAX_INSTANCES, |candidate| {
        flow.pending.contains_key(&SessionKey {
            project_id,
            agent: candidate.clone(),
        })
    })
    .unwrap_or_else(Agent::ember)
}

fn pick_team_instance(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    recipient: &Agent,
    item_id: Option<&str>,
) -> Agent {
    if replica_of(recipient.as_str()).is_some() {
        return recipient.clone();
    }
    let max_instances = load_orchestration(app)
        .ok()
        .flatten()
        .and_then(|snapshot| placement_of(&snapshot, recipient).map(|p| state.economy.max_instances_of(p.max_instances)))
        .unwrap_or(1);
    if max_instances <= 1 {
        return recipient.clone();
    }
    let Ok(flow) = state.flow.lock() else {
        return recipient.clone();
    };
    let key_of = |candidate: &Agent| SessionKey {
        project_id,
        agent: candidate.clone(),
    };
    instances::pick_for_item(
        recipient,
        max_instances,
        |candidate| item_id.is_some_and(|item| flow.running.get(&key_of(candidate)).is_some_and(|running| running == item)),
        |candidate| {
            let key = key_of(candidate);
            flow.pending.contains_key(&key) || flow.running.contains_key(&key)
        },
        |candidate| {
            item_id.is_some_and(|item| {
                state
                    .turn_plans
                    .get(candidate, Some(project_id), Some(item))
                    .is_some()
            })
        },
    )
    .unwrap_or_else(|| recipient.clone())
}

pub(super) fn request_instance(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    recipient: &Agent,
    item_id: Option<&str>,
) -> Agent {
    if *recipient == Agent::ember() {
        pick_ember_instance(state, project_id)
    } else {
        pick_team_instance(app, state, project_id, recipient, item_id)
    }
}

// Quem está no meio de um turno nesta conversa (o destinatário ou uma réplica): como na thread, a mensagem do
// usuário é dele, mesmo com outra instância livre.
pub(super) fn conversation_instance(
    state: &AppState,
    project_id: i64,
    recipient: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> Option<Agent> {
    if let Some(agent) = state.steering.team_turn(project_id, recipient, item_id, channel_id) {
        return Some(agent);
    }
    let flow = state.flow.lock().ok()?;
    flow.pending
        .keys()
        .filter(|key| key.project_id == project_id && is_agent_or_replica(key.agent.as_str(), recipient))
        // Quem só espera um lote ou uma decisão não está em turno.
        .filter(|key| flow.agent_states.get(&(project_id, key.agent.clone())) != Some(&AgentState::Waiting))
        .filter(|key| {
            let running = flow.running.get(*key);
            let channel = flow.agent_channels.get(&(project_id, key.agent.clone(), running.cloned())).copied();
            same_conversation(running.map(String::as_str), channel, item_id, channel_id)
        })
        .map(|key| key.agent.clone())
        .min_by_key(|agent| (agent != recipient, agent.to_string()))
}

// Mesma escolha de instância que o pedido faria agora; ocupada quer dizer que ele entraria na fila dela.
pub fn request_target(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    recipient: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> Result<(Agent, bool), FlowError> {
    if let Some(agent) = conversation_instance(state, project_id, recipient, item_id, channel_id) {
        return Ok((agent, true));
    }
    let agent = request_instance(app, state, project_id, recipient, item_id);
    let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let busy = flow.pending.contains_key(&SessionKey {
        project_id,
        agent: agent.clone(),
    });
    Ok((agent, busy))
}
