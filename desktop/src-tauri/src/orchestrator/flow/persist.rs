use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{DbError, DbState, SETTING_PENDING_ORCHESTRATION};
use crate::diagnostics::guard_step;
use crate::state::{
    AppState, DeferredWake, HeldRequest, PendingReminder, RequestContext, WaitingDelegation,
    WaitingReason,
};

use super::super::task_card::{self, PausedRequest};
use super::release_held;

const EMPTY_SNAPSHOT: &str = "{}";
const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(5);

// Esperas, avisos adiados e pedidos segurados vivem só em memória: no fechamento do app vão para o banco e voltam na
// abertura, para nenhum trabalho combinado entre agentes sumir com o reinício.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct PendingOrchestration {
    waiting: Vec<SavedWaiting>,
    deferred_wakes: Vec<SavedWake>,
    held_requests: Vec<HeldRequest>,
    paused_requests: Vec<PausedRequest>,
    ordered: Vec<SavedCardOrder>,
    reminded: Vec<SavedReminder>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedCardOrder {
    project_id: i64,
    item_id: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedReminder {
    project_id: i64,
    item_id: String,
    reminder: PendingReminder,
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
            && self.ordered.is_empty()
            && self.reminded.is_empty()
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

// Cópia do que ainda espera em memória, sem tirar nada de lá.
fn snapshot(state: &AppState) -> PendingOrchestration {
    let mut pending = PendingOrchestration {
        paused_requests: task_card::paused_requests(state),
        ..PendingOrchestration::default()
    };
    if let Ok(flow) = state.flow.lock() {
        for (project_id, queue) in &flow.waiting {
            pending.waiting.extend(queue.iter().map(|entry| SavedWaiting {
                project_id: *project_id,
                base: entry.base.clone(),
                text: entry.text.clone(),
                context: entry.context.clone(),
                reason: entry.reason,
            }));
        }
        for ((project_id, leader_base), wakes) in &flow.deferred_wakes {
            pending.deferred_wakes.extend(wakes.iter().map(|wake| SavedWake {
                project_id: *project_id,
                leader_base: leader_base.clone(),
                wake: wake.clone(),
            }));
        }
        pending.held_requests = flow.held_requests.clone();
        pending.ordered = flow
            .ordered
            .iter()
            .map(|(project_id, item_id)| SavedCardOrder {
                project_id: *project_id,
                item_id: item_id.clone(),
            })
            .collect();
        pending
            .ordered
            .sort_by(|a, b| a.project_id.cmp(&b.project_id).then_with(|| a.item_id.cmp(&b.item_id)));
        pending.reminded = flow
            .reminded
            .iter()
            .map(|((project_id, item_id), reminder)| SavedReminder {
                project_id: *project_id,
                item_id: item_id.clone(),
                reminder: reminder.clone(),
            })
            .collect();
        pending
            .reminded
            .sort_by(|a, b| a.project_id.cmp(&b.project_id).then_with(|| a.item_id.cmp(&b.item_id)));
    }
    pending
}

fn write_snapshot(app: &AppHandle, pending: &PendingOrchestration) -> Result<String, DbError> {
    let json = if pending.is_empty() {
        EMPTY_SNAPSHOT.to_string()
    } else {
        serde_json::to_string(pending).map_err(|error| DbError::InvalidSetting(
            SETTING_PENDING_ORCHESTRATION.to_string(),
            error.to_string(),
        ))?
    };
    let db_state = app.state::<DbState>();
    if let Some(db) = db_state.db() {
        db.save_setting(SETTING_PENDING_ORCHESTRATION, &json)?;
    }
    Ok(json)
}

// Chamado no encerramento: grava de uma vez e tira da memória o que ainda espera.
pub(crate) fn save_pending(app: &AppHandle, state: &AppState) -> Result<(), DbError> {
    write_snapshot(app, &snapshot(state))?;
    if let Ok(mut flow) = state.flow.lock() {
        flow.waiting.clear();
        flow.deferred_wakes.clear();
        flow.held_requests.clear();
        flow.ordered.clear();
        flow.reminded.clear();
    }
    Ok(())
}

// Queda, kill do processo ou atualização não passam pelo encerramento: sem gravação periódica, as esperas somem.
pub(crate) fn spawn_pending_autosave(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(AUTOSAVE_INTERVAL);
        let mut last_saved = EMPTY_SNAPSHOT.to_string();
        loop {
            ticker.tick().await;
            guard_step("pending_autosave", || autosave_pending(&app, &mut last_saved));
        }
    });
}

// Só grava quando o conteúdo mudou desde a última gravação.
pub(crate) fn autosave_pending(app: &AppHandle, last_saved: &mut String) {
    let pending = snapshot(&app.state::<AppState>());
    let current = serde_json::to_string(&pending).unwrap_or_default();
    let unchanged = if pending.is_empty() { last_saved == EMPTY_SNAPSHOT } else { *last_saved == current };
    if unchanged {
        return;
    }
    if let Ok(saved) = write_snapshot(app, &pending) {
        *last_saved = saved;
    }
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
        // Batches existem apenas em memória e não sobrevivem ao reinício; limpar `batch` evita que
        // delegações restauradas descartem a resposta ao tentar fechar um batch inexistente.
        for mut entry in pending.waiting {
            entry.context.batch = None;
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
        for mut held in pending.held_requests {
            held.context.batch = None;
            flow.held_requests.push(held);
        }
        for order in pending.ordered {
            flow.ordered.insert((order.project_id, order.item_id));
        }
        for entry in pending.reminded {
            flow.reminded
                .insert((entry.project_id, entry.item_id), entry.reminder);
        }
    }
    let mut paused_requests = pending.paused_requests;
    for paused in &mut paused_requests {
        paused.context.batch = None;
    }
    task_card::restore_paused_requests(&state, paused_requests);
    for project_id in projects {
        release_held(app, &state, project_id);
    }
    Ok(())
}
