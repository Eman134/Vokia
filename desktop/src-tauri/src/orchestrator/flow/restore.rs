use std::collections::{HashMap, VecDeque};

use tauri::{AppHandle, Manager};

use crate::db::{DbState, PersistedFlowJob};
use crate::session_key::SessionKey;
use crate::state::{AppState, QueuedJob};

use super::dispatch::spawn_flow;

// Lotes não sobrevivem ao reinício: o job restaurado volta como pedido avulso.
fn restored_job(mut job: PersistedFlowJob) -> QueuedJob {
    job.context.batch = None;
    QueuedJob::new(Some(job.id), job.text, job.context)
}

// Cada sessão com fila persistida volta: se já tem fluxo vivo, os jobs entram atrás; senão o primeiro roda e o resto espera.
pub(crate) async fn restore_flow_queue(app: AppHandle) {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    let Ok(jobs) = db.list_flow_queue() else {
        return;
    };
    let mut grouped: HashMap<SessionKey, Vec<PersistedFlowJob>> = HashMap::new();
    for job in jobs {
        let key = SessionKey {
            project_id: job.project_id,
            agent: job.agent.clone(),
        };
        grouped.entry(key).or_default().push(job);
    }
    let state = app.state::<AppState>();
    for (key, session_jobs) in grouped {
        let mut queued = session_jobs.into_iter().map(restored_job);
        let Some(head) = queued.next() else {
            continue;
        };
        let head_to_run = {
            let Ok(mut flow) = state.flow.lock() else {
                continue;
            };
            match flow.pending.get_mut(&key) {
                Some(pending) => {
                    pending.push_back(head);
                    pending.extend(queued);
                    None
                }
                None => {
                    flow.pending.insert(key.clone(), queued.collect::<VecDeque<_>>());
                    Some(head)
                }
            }
        };
        let Some(head) = head_to_run else {
            continue;
        };
        if let Some(id) = head.db_id {
            let _ = db.remove_flow_job(id);
        }
        spawn_flow(&app, key, head.text, head.context);
    }
}
