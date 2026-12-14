use std::collections::BTreeSet;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{DbError, DbState, SETTING_PENDING_ORCHESTRATION};
use crate::state::{
    AppState, DeferredWake, HeldRequest, RequestContext, WaitingDelegation, WaitingReason,
};

use super::super::task_card::{self, PausedRequest};
use super::release_held;

const EMPTY_SNAPSHOT: &str = "{}";

// Esperas, avisos adiados e pedidos segurados vivem só em memória: no fechamento do app vão para o banco e voltam na
// abertura, para nenhum trabalho combinado entre agentes sumir com o reinício.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct PendingOrchestration {
    waiting: Vec<SavedWaiting>,
    deferred_wakes: Vec<SavedWake>,
    held_requests: Vec<HeldRequest>,
    paused_requests: Vec<PausedRequest>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedWaiting {
    project_id: i64,
    base: Agent,
    text: String,
    context: RequestContext,
    reason: WaitingReason,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedWake {
    project_id: i64,
    leader_base: Agent,
    wake: DeferredWake,
}

impl PendingOrchestration {
    fn is_empty(&self) -> bool {
        self.waiting.is_empty()
            && self.deferred_wakes.is_empty()
            && self.held_requests.is_empty()
            && self.paused_requests.is_empty()
    }

    fn projects(&self) -> BTreeSet<i64> {
        self.waiting
            .iter()
            .map(|entry| entry.project_id)
            .chain(self.deferred_wakes.iter().map(|entry| entry.project_id))
            .chain(self.held_requests.iter().map(|request| request.project_id))
            .collect()
    }
}

// Chamado no encerramento: tira da memória o que ainda espera e grava de uma vez.
pub(crate) fn save_pending(app: &AppHandle, state: &AppState) -> Result<(), DbError> {
    let mut pending = PendingOrchestration {
        paused_requests: task_card::paused_requests(state),
        ..PendingOrchestration::default()
    };
    if let Ok(mut flow) = state.flow.lock() {
        for (project_id, queue) in flow.waiting.drain() {
            pending.waiting.extend(queue.into_iter().map(|entry| SavedWaiting {
                project_id,
                base: entry.base,
                text: entry.text,
                context: entry.context,
                reason: entry.reason,
            }));
        }
        for ((project_id, leader_base), wakes) in flow.deferred_wakes.drain() {
            pending.deferred_wakes.extend(wakes.into_iter().map(|wake| SavedWake {
                project_id,
                leader_base: leader_base.clone(),
                wake,
            }));
        }
        pending.held_requests = std::mem::take(&mut flow.held_requests);
    }
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return Ok(());
    };
    let json = if pending.is_empty() {
        EMPTY_SNAPSHOT.to_string()
    } else {
        serde_json::to_string(&pending).map_err(|error| DbError::InvalidSetting(
            SETTING_PENDING_ORCHESTRATION.to_string(),
            error.to_string(),
        ))?
    };
    db.save_setting(SETTING_PENDING_ORCHESTRATION, &json)
}

// Chamado na abertura, depois das decisões restauradas: devolve tudo à memória e reapresenta o que já pode seguir.
pub(crate) fn restore_pending(app: &AppHandle) -> Result<(), DbError> {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return Ok(());
    };
    let Some(raw) = db.load_settings()?.remove(SETTING_PENDING_ORCHESTRATION) else {
        return Ok(());
    };
    // Limpa antes de reapresentar: uma queda durante a restauração não repete os pedidos na próxima abertura.
    db.save_setting(SETTING_PENDING_ORCHESTRATION, EMPTY_SNAPSHOT)?;
    // Snapshot ilegível (versão antiga) não impede a abertura: o que havia nele se perde, como antes desta gravação.
    let Ok(pending) = serde_json::from_str::<PendingOrchestration>(&raw) else {
        return Ok(());
    };
    if pending.is_empty() {
        return Ok(());
    }
    let state = app.state::<AppState>();
    let projects = pending.projects();
    if let Ok(mut flow) = state.flow.lock() {
        for entry in pending.waiting {
            flow.waiting
                .entry(entry.project_id)
                .or_default()
                .push_back(WaitingDelegation {
                    base: entry.base,
                    text: entry.text,
                    context: entry.context,
                    reason: entry.reason,
                    queued_at: Instant::now(),
                });
        }
        for entry in pending.deferred_wakes {
            flow.defer_wake(entry.project_id, entry.leader_base, entry.wake);
        }
        flow.held_requests.extend(pending.held_requests);
    }
    task_card::restore_paused_requests(&state, pending.paused_requests);
    for project_id in projects {
        release_held(app, &state, project_id);
    }
    Ok(())
}
