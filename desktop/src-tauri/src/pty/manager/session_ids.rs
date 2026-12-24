use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};

use tauri::{AppHandle, Manager};

use crate::db::{
    Db, PersistedPtySession,
};

use super::registry::PtyManager;
use super::session::{PtySession, SESSION_TRACKER_INTERVAL, now_ms, with_app_db};
use super::super::session_resume::{
    discover_session_id, extract_resume_session_id_from_output, session_exists_on_disk, PtySessionDriver,
};

/// Atualiza periodicamente os IDs de sessão CLI dos terminais PTY abertos.
pub fn spawn_session_tracker(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(SESSION_TRACKER_INTERVAL);
        interval.tick().await;
        loop {
            interval.tick().await;
            let Some(state) = app.try_state::<crate::state::AppState>() else {
                break;
            };
            if !state.pty.has_live_trackable_sessions() {
                continue;
            }
            let handle = app.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                if let Some(st) = handle.try_state::<crate::state::AppState>() {
                    st.pty.refresh_session_ids(&handle);
                }
            })
            .await;
        }
    });
}
/// Id que o CLI imprime ao sair. Só vale com o processo encerrado: aberto, a tela pode citar outras sessões.
fn exit_hint_id(
    driver: &dyn PtySessionDriver,
    roots: &[PathBuf],
    cwd: &str,
    session: &PtySession,
) -> Option<String> {
    extract_resume_session_id_from_output(driver, &session.replay_utf8())
        .filter(|id| session_exists_on_disk(driver, roots, id, cwd))
}

impl PtyManager {

    pub fn has_live_trackable_sessions(&self) -> bool {
        let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        map.values().any(|session| {
            let trackable = session
                .meta
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .session_driver
                .is_some_and(|d| d.supports_session_resume());
            let is_alive = session
                .runtime
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .is_some_and(|rt| rt.alive.load(Ordering::SeqCst));
            trackable && is_alive
        })
    }

    pub fn refresh_session_ids(&self, app: &AppHandle) {
        let sessions: Vec<Arc<PtySession>> = {
            let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            map.values().cloned().collect()
        };
        if sessions.is_empty() {
            return;
        }

        let mut claimed: HashSet<String> = HashSet::new();
        for session in &sessions {
            let meta = session.meta.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(ref cid) = meta.info.cli_session_id {
                claimed.insert(cid.clone());
            }
        }
        if let Some(Ok(agent_ids)) = with_app_db(app, |db| db.agent_cli_session_ids()) {
            claimed.extend(agent_ids);
        }
        if let Some(Ok(ws)) = with_app_db(app, |db| db.load_pty_workspace()) {
            for saved in ws.sessions {
                if let Some(cid) = saved.cli_session_id {
                    claimed.insert(cid);
                }
            }
        }

        for session in sessions.into_iter().filter(|session| !session.hibernated.load(Ordering::SeqCst)) {
            self.refresh_single_session_id(app, &session, &mut claimed);
        }
    }

    pub(super) fn refresh_single_session_id(
        &self,
        app: &AppHandle,
        session: &Arc<PtySession>,
        claimed: &mut HashSet<String>,
    ) {
        let (driver, roots, cwd, current_cli_id, pid) = {
            let meta = session.meta.lock().unwrap_or_else(PoisonError::into_inner);
            (
                meta.session_driver,
                meta.storage_roots.clone(),
                meta.info.cwd.clone(),
                meta.info.cli_session_id.clone(),
                meta.info.pid,
            )
        };
        let Some(driver) = driver else {
            return;
        };
        if !driver.supports_session_resume() {
            return;
        }
        let runtime = session
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let (alive, spawned_at_ms, pre_existing) = match runtime {
            Some(rt) => (rt.alive.load(Ordering::SeqCst), rt.spawned_at_ms, rt.pre_existing_ids.clone()),
            None => (false, 0, HashSet::new()),
        };

        if alive {
            if let Some(owned) = pid.and_then(|pid| driver.session_id_of_process(&roots, pid, spawned_at_ms)) {
                if current_cli_id.as_deref() != Some(owned.as_str()) {
                    self.commit_cli_session_id(app, session, &owned, claimed);
                }
                return;
            }
        } else if let Some(hinted) = exit_hint_id(driver, &roots, &cwd, session) {
            if current_cli_id.as_deref() != Some(hinted.as_str()) {
                self.commit_cli_session_id(app, session, &hinted, claimed);
                return;
            }
        }

        if current_cli_id.is_none() {
            if let Some(found) = discover_session_id(
                driver,
                &roots,
                &cwd,
                spawned_at_ms,
                &pre_existing,
                claimed,
            ) {
                self.commit_cli_session_id(app, session, &found, claimed);
            }
        }
    }

    pub(super) fn commit_cli_session_id(
        &self,
        app: &AppHandle,
        session: &Arc<PtySession>,
        new_id: &str,
        claimed: &mut HashSet<String>,
    ) {
        claimed.insert(new_id.to_string());
        let updated_at = now_ms();
        {
            let mut meta = session.meta.lock().unwrap_or_else(PoisonError::into_inner);
            meta.info.cli_session_id = Some(new_id.to_string());
            meta.updated_at = updated_at;
        }
        with_app_db(app, |db| {
            let _ = db.update_pty_cli_session_id(&session.id, Some(new_id), updated_at);
        });
    }

    pub fn refresh_and_persist_all(&self, app: &AppHandle, db: &Db) {
        self.refresh_session_ids(app);
        let sessions: Vec<Arc<PtySession>> = {
            let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            map.values().cloned().collect()
        };
        if sessions.is_empty() {
            return;
        }
        let mut persisted: Vec<PersistedPtySession> =
            sessions.iter().map(|s| s.to_persisted()).collect();
        persisted.sort_by_key(|s| (s.position, s.created_at));
        let _ = db.sync_pty_sessions(&persisted);
    }
}
