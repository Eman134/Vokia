use std::collections::HashSet;
use std::sync::PoisonError;

use tauri::AppHandle;

use crate::db::{
    PersistedPtyWorkspaceState, LAYOUT_AUTO, LAYOUT_COLUMNS,
};
use crate::i18n::{self, locale_from_app};
use crate::providers::ProviderRegistry;

use super::registry::PtyManager;
use super::session::{now_ms, PtyRestoreWorkspaceResult, PtyWorkspaceSnapshot, PtyWorkspaceState, PtyWorkspaceStateUpdate, with_app_db};
use super::slot_spawn::SlotLaunchSpec;

impl PtyManager {

    pub fn load_workspace(&self, app: &AppHandle, include_replay: bool) -> PtyWorkspaceSnapshot {
        self.refresh_session_ids(app);
        let sessions = self.list_raw(include_replay);
        let live_ids: HashSet<String> = sessions.iter().map(|s| s.id.clone()).collect();

        let (mut state, pending_sessions) =
            match with_app_db(app, |db| db.load_pty_workspace().ok()).flatten() {
                Some(persisted) => {
                    let pending = persisted
                        .sessions
                        .into_iter()
                        .filter(|s| !live_ids.contains(&s.id))
                        .collect::<Vec<_>>();
                    (persisted.state, pending)
                }
                None => (PersistedPtyWorkspaceState::default(), Vec::new()),
            };

        if sessions.is_empty() && pending_sessions.is_empty() {
            state.workspace_open = false;
            state.focused_id = None;
            state.zoomed_id = None;
        }
        PtyWorkspaceSnapshot {
            state,
            sessions,
            pending_sessions,
        }
    }

    pub fn restore_workspace(
        &self,
        app: &AppHandle,
        providers: &ProviderRegistry,
        initial_context: Option<&str>,
    ) -> PtyRestoreWorkspaceResult {
        let _guard = self
            .restore_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        self.refresh_session_ids(app);

        let Some(persisted) = with_app_db(app, |db| db.load_pty_workspace().ok()).flatten() else {
            return PtyRestoreWorkspaceResult {
                sessions: self.list_raw(false),
                errors: Vec::new(),
            };
        };

        let mut errors = Vec::new();
        for saved in persisted.sessions {
            let already_loaded = {
                let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
                map.get(&saved.id).cloned()
            };
            if already_loaded.is_some() {
                continue;
            }
            let spec = SlotLaunchSpec::from_persisted(&saved);
            match self.spawn_slot(app, providers, spec, initial_context, None) {
                Ok(session) => {
                    let record = session.to_persisted();
                    with_app_db(app, |db| {
                        let _ = db.upsert_pty_session(&record);
                    });
                }
                Err(err) => {
                    errors.push(format!("{}: {err}", saved.title));
                }
            }
        }

        let sessions = self.list_raw(false);
        let mut ws_state = persisted.state;
        if !sessions.is_empty() {
            ws_state.workspace_open = true;
            with_app_db(app, |db| {
                let _ = db.save_pty_workspace_state(&ws_state);
            });
        }

        PtyRestoreWorkspaceResult { sessions, errors }
    }

    pub fn save_workspace_state(
        &self,
        app: &AppHandle,
        patch: PtyWorkspaceStateUpdate,
    ) -> Result<PtyWorkspaceState, String> {
        let locale = locale_from_app(app);
        let Some(result) = with_app_db(app, |db| {
            let mut current = db
                .load_pty_workspace()
                .map(|ws| ws.state)
                .unwrap_or_default();
            if let Some(open) = patch.workspace_open {
                current.workspace_open = open;
            }
            if let Some(dock) = patch.dock_mode {
                current.dock_mode = dock;
            }
            if let Some(layout) = patch.layout_mode {
                current.layout_mode = if layout.trim().eq_ignore_ascii_case(LAYOUT_COLUMNS) {
                    LAYOUT_COLUMNS.to_string()
                } else {
                    LAYOUT_AUTO.to_string()
                };
            }
            if let Some(focused) = patch.focused_id {
                current.focused_id = focused;
            }
            if let Some(zoomed) = patch.zoomed_id {
                current.zoomed_id = zoomed;
            }
            db.save_pty_workspace_state(&current)
                .map(|()| current)
                .map_err(|e| i18n::format(locale, "pty.workspaceSaveFailed", &[("error", &e.to_string())]))
        }) else {
            return Ok(PersistedPtyWorkspaceState::default());
        };
        result
    }

    pub fn reorder_sessions(&self, app: &AppHandle, ordered_ids: &[String]) -> Result<(), String> {
        let locale = locale_from_app(app);
        let updated_at = now_ms();
        {
            let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            let mut live: Vec<(i64, u64, String)> = map
                .values()
                .map(|session| {
                    let meta = session.meta.lock().unwrap_or_else(PoisonError::into_inner);
                    (meta.position, meta.info.created_at, meta.info.id.clone())
                })
                .collect();
            live.sort_by_key(|(pos, created_at, _)| (*pos, *created_at));

            let mut next_order: Vec<String> = Vec::with_capacity(live.len());
            for id in ordered_ids {
                if map.contains_key(id) && !next_order.iter().any(|added| added == id) {
                    next_order.push(id.clone());
                }
            }
            for (_, _, id) in live {
                if !next_order.iter().any(|added| added == &id) {
                    next_order.push(id);
                }
            }
            for (position, id) in next_order.iter().enumerate() {
                if let Some(session) = map.get(id) {
                    let mut meta = session.meta.lock().unwrap_or_else(PoisonError::into_inner);
                    meta.position = position as i64;
                    meta.updated_at = updated_at;
                }
            }
        }
        if let Some(res) = with_app_db(app, |db| {
            db.reorder_pty_sessions(ordered_ids, updated_at)
                .map_err(|e| i18n::format(locale, "pty.reorderFailed", &[("error", &e.to_string())]))
        }) {
            res?;
        }
        Ok(())
    }
}
