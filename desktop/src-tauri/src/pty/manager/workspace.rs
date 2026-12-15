use std::collections::HashSet;
use std::sync::PoisonError;

use tauri::AppHandle;

use crate::db::{
    PersistedPtyWorkspaceState, DEFAULT_DOCK_FRACTION,
    LAYOUT_AUTO, LAYOUT_COLUMNS, MAX_DOCK_FRACTION, MIN_DOCK_FRACTION,
};
use crate::i18n::{self, locale_from_app};
use crate::providers::ProviderRegistry;

use super::registry::PtyManager;
use super::session::{PtyRestoreWorkspaceResult, PtyWorkspaceSnapshot, PtyWorkspaceState, PtyWorkspaceStateUpdate, with_app_db};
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
                sessions: self.list_raw(true),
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

        let sessions = self.list_raw(true);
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
            if let Some(fraction) = patch.dock_fraction {
                current.dock_fraction = if fraction.is_finite() {
                    fraction.clamp(MIN_DOCK_FRACTION, MAX_DOCK_FRACTION)
                } else {
                    DEFAULT_DOCK_FRACTION
                };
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
}
