use tauri::AppHandle;

use crate::agents::{replica_of, Agent};
use crate::orchestration::instances;
use crate::orchestration::snapshot::placement_of;
use crate::session_key::SessionKey;
use crate::state::AppState;

use super::super::error::FlowError;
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

// Mesma escolha de instância que o pedido faria agora; ocupada quer dizer que ele entraria na fila dela.
pub fn request_target(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    recipient: &Agent,
    item_id: Option<&str>,
) -> Result<(Agent, bool), FlowError> {
    let agent = request_instance(app, state, project_id, recipient, item_id);
    let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let busy = flow.pending.contains_key(&SessionKey {
        project_id,
        agent: agent.clone(),
    });
    Ok((agent, busy))
}
