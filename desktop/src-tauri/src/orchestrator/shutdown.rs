use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::state::AppState;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShutdownReport {
    pub interrupted_runs: usize,
    pub pending_decisions: usize,
}

/// Encerramento seguro do Vokia (`141`):
/// 1. Descarta confirmações destrutivas não respondidas em memória (fail-closed).
/// 2. Marca execuções ativas (`em_andamento`) como `interrompido` no banco para retomada posterior.
/// 3. Faz checkpoint do WAL SQLite para saída limpa.
/// 4. Encerra sessões de agentes e terminais PTY.
pub fn graceful_shutdown(app: &AppHandle, state: &AppState) -> ShutdownReport {
    if let Ok(mut pending) = state.pending_command_confirmations.lock() {
        pending.clear();
    }
    if let Ok(mut retries) = state.approved_command_retries.lock() {
        retries.clear();
    }
    let pending_decisions = state
        .decisions
        .lock()
        .map(|decisions| decisions.len())
        .unwrap_or(0);

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);

    // Antes do checkpoint do WAL: o que esperava em memória entra no banco com o resto.
    let _ = crate::orchestrator::save_pending(app, state);

    let interrupted_runs = app
        .try_state::<DbState>()
        .and_then(|db_state| db_state.db().map(|db| {
            state.pty.refresh_and_persist_all(app, db);
            let count = db.mark_running_interrupted(now_ms).unwrap_or(0);
            db.checkpoint_wal();
            count
        }))
        .unwrap_or(0);

    state.steering.freeze_progress();
    state.sessions.close_all();
    state.pty.kill_all();
    let _ = state.awake.set_active(false);

    ShutdownReport {
        interrupted_runs,
        pending_decisions,
    }
}
