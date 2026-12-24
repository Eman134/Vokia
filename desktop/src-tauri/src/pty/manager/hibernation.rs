use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tokio::time::MissedTickBehavior;

use crate::claude::{kill_process_tree, list_descendant_processes, process_started_at_ms, MAX_DESCENDANT_PROCESSES};
use crate::i18n::locale_from_app;
use crate::state::AppState;

use super::registry::{terminal_not_found, PtyManager};
use super::session::{is_typed_input, now_ms, with_app_db, PtyRuntime, PtySession, PtySessionInfo};
use super::super::PTY_SESSION_UPDATED_EVENT;

const SWEEP_INTERVAL: Duration = Duration::from_secs(60);
// Os servidores MCP sobem com a CLI; um filho posterior é trabalho do agente (servidor de dev, teste, build).
const STARTUP_CHILDREN_WINDOW_MS: u64 = 20_000;

/// Fecha o processo dos terminais parados. O painel fica com a tela e a sessão volta por `--resume` quando for usada.
pub fn spawn_hibernation(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(SWEEP_INTERVAL);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            let handle = app.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let limit = with_app_db(&handle, |db| db.terminal_hibernation_minutes().ok().flatten()).flatten();
                if let (Some(minutes), Some(state)) = (limit, handle.try_state::<AppState>()) {
                    state.pty.hibernate_idle(&handle, Duration::from_secs(minutes * 60));
                }
            })
            .await;
        }
    });
}

impl PtyManager {
    pub(crate) fn hibernate_idle(&self, app: &AppHandle, idle_limit: Duration) {
        let sessions: Vec<Arc<PtySession>> =
            self.sessions.lock().unwrap_or_else(PoisonError::into_inner).values().cloned().collect();
        for session in sessions {
            if !session.is_idle(idle_limit) {
                continue;
            }
            if session.hibernate() {
                let _ = app.emit(PTY_SESSION_UPDATED_EVENT, session.snapshot(false));
            }
        }
    }

    /// `Some(true)` quando a entrada deve reabrir o terminal hibernado e `Some(false)` quando deve ser descartada:
    /// resposta automática do xterm não é uso. `None` com o processo aberto.
    pub fn hibernated_input_wakes(&self, id: &str, data: &str) -> Option<bool> {
        self.get(id)
            .filter(|session| session.hibernated.load(Ordering::SeqCst))
            .map(|_| is_typed_input(data))
    }

    pub fn set_keep_awake(&self, app: &AppHandle, id: &str, keep_awake: bool) -> Result<PtySessionInfo, String> {
        let session = self.get(id).ok_or_else(|| terminal_not_found(locale_from_app(app), id))?;
        if let Some(saved) = with_app_db(app, |db| db.set_terminal_keep_awake(id, keep_awake)) {
            saved.map_err(|error| error.to_string())?;
        }
        session.keep_awake.store(keep_awake, Ordering::SeqCst);
        let info = session.snapshot(false);
        let _ = app.emit(PTY_SESSION_UPDATED_EVENT, &info);
        Ok(info)
    }
}

impl PtySession {
    fn live_runtime(&self) -> Option<Arc<PtyRuntime>> {
        self.runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .filter(|runtime| runtime.alive.load(Ordering::SeqCst))
    }

    // Só hiberna o que volta igual: turno encerrado e gravado, nada digitado sem enviar e nenhum trabalho em segundo plano.
    fn is_idle(&self, idle_limit: Duration) -> bool {
        if self.keep_awake.load(Ordering::SeqCst) || self.has_draft.load(Ordering::SeqCst) {
            return false;
        }
        let Some(runtime) = self.live_runtime() else {
            return false;
        };
        let last_input = self.last_input_ms.load(Ordering::SeqCst).max(runtime.spawned_at_ms);
        let quiet_before = now_ms().saturating_sub(idle_limit.as_millis() as u64);
        if last_input > quiet_before {
            return false;
        }
        let (driver, roots, cwd, session_id, pid) = {
            let meta = self.meta.lock().unwrap_or_else(PoisonError::into_inner);
            let (Some(driver), Some(session_id), Some(pid)) =
                (meta.session_driver, meta.info.cli_session_id.clone(), meta.info.pid)
            else {
                return false;
            };
            (driver, meta.storage_roots.clone(), meta.info.cwd.clone(), session_id, pid)
        };
        driver
            .settled_since_ms(&roots, &session_id, &cwd)
            .is_some_and(|settled_at| settled_at <= quiet_before)
            && !has_working_children(pid, runtime.spawned_at_ms)
            // Listar processos demora: quem digitou nesse meio tempo está usando o terminal.
            && !self.has_draft.load(Ordering::SeqCst)
            && self.last_input_ms.load(Ordering::SeqCst) <= quiet_before
    }

    fn hibernate(&self) -> bool {
        let runtime = {
            let mut slot = self.runtime.lock().unwrap_or_else(PoisonError::into_inner);
            // Marcado com o runtime preso: quem escreve logo depois já vê o terminal como hibernado e o acorda.
            let Some(runtime) = slot.take() else {
                return false;
            };
            self.hibernated.store(true, Ordering::SeqCst);
            runtime
        };
        let pid = self.meta.lock().unwrap_or_else(PoisonError::into_inner).info.pid.take();
        if let Some(pid) = pid {
            kill_process_tree(pid);
        }
        runtime.close();
        true
    }
}

// Filho sem horário legível ou lista cortada no limite conta como trabalho: na dúvida o terminal fica aberto.
fn has_working_children(pid: u32, spawned_at_ms: u64) -> bool {
    let children = list_descendant_processes(pid);
    children.len() >= MAX_DESCENDANT_PROCESSES
        || children.iter().any(|child| {
            process_started_at_ms(child.pid)
                .is_none_or(|started_at| started_at > spawned_at_ms + STARTUP_CHILDREN_WINDOW_MS)
        })
}
