use std::sync::PoisonError;
use std::sync::atomic::Ordering;

use tauri::AppHandle;

use crate::i18n::{self, locale_from_app};
use crate::providers::ProviderRegistry;

use super::registry::{terminal_not_found, PtyManager};
use super::session::{PtySessionInfo, PtySpawnRequest, now_ms, with_app_db};
use super::slot_spawn::SlotLaunchSpec;

impl PtyManager {

    pub fn spawn(
        &self,
        app: &AppHandle,
        providers: &ProviderRegistry,
        req: PtySpawnRequest,
        initial_context: Option<&str>,
    ) -> Result<PtySessionInfo, String> {
        let provider_id = req.provider_id.trim().to_string();
        if provider_id.is_empty() {
            return Err(i18n::text(locale_from_app(app), "pty.providerMissing").to_string());
        }

        // Antes de criar um novo terminal, captura IDs de sessões ativas para não colidir no mesmo cwd.
        self.refresh_session_ids(app);

        let id = self.allocate_slot_id();
        let created_at = now_ms();
        let next_position = with_app_db(app, |db| db.load_pty_workspace().ok())
            .flatten()
            .map(|ws| {
                ws.sessions
                    .iter()
                    .map(|s| s.position)
                    .max()
                    .map_or(0, |m| m + 1)
            })
            .unwrap_or(0);

        let session = self.spawn_slot(
            app,
            providers,
            SlotLaunchSpec {
                id: id.clone(),
                position: next_position,
                provider_id,
                model: req.model,
                effort: req.effort,
                cwd: req.cwd,
                cols: req.cols,
                rows: req.rows,
                title: req.title,
                command: req.command,
                live_title: None,
                candidate_cli_session_id: None,
                created_at,
                fallback_attempted: false,
            },
            initial_context,
            None,
        )?;

        let info = session.snapshot(false);
        let persisted = session.to_persisted();
        with_app_db(app, |db| {
            let _ = db.upsert_pty_session(&persisted);
            let mut ws_state = db
                .load_pty_workspace()
                .map(|ws| ws.state)
                .unwrap_or_default();
            ws_state.workspace_open = true;
            ws_state.focused_id = Some(id);
            ws_state.zoomed_id = None;
            let _ = db.save_pty_workspace_state(&ws_state);
        });
        Ok(info)
    }

    pub fn resume_session(
        &self,
        app: &AppHandle,
        providers: &ProviderRegistry,
        id: &str,
        initial_context: Option<&str>,
        force: bool,
    ) -> Result<PtySessionInfo, String> {
        // Duas teclas num terminal hibernado pedem a volta ao mesmo tempo: a segunda encontra o processo já aberto.
        let _guard = self.restore_lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.refresh_session_ids(app);

        let existing = {
            let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            map.get(id).cloned()
        };

        if let Some(session) = existing {
            let is_alive = session
                .runtime
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .is_some_and(|rt| rt.alive.load(Ordering::SeqCst));
            if is_alive && !force {
                return Ok(session.snapshot(false));
            }
            let persisted = session.to_persisted();
            let launch_command = session.meta.lock().unwrap_or_else(PoisonError::into_inner).launch_command.clone();
            let spec = SlotLaunchSpec { command: launch_command, ..SlotLaunchSpec::from_persisted(&persisted) };
            let updated = self.spawn_slot(app, providers, spec, initial_context, Some(session))?;
            let record = updated.to_persisted();
            with_app_db(app, |db| {
                let _ = db.upsert_pty_session(&record);
            });
            return Ok(updated.snapshot(false));
        }

        let saved = with_app_db(app, |db| db.load_pty_workspace().ok())
            .flatten()
            .and_then(|ws| ws.sessions.into_iter().find(|s| s.id == id))
            .ok_or_else(|| terminal_not_found(locale_from_app(app), id))?;
        let spec = SlotLaunchSpec::from_persisted(&saved);
        let spawned = self.spawn_slot(app, providers, spec, initial_context, None)?;
        let record = spawned.to_persisted();
        with_app_db(app, |db| {
            let _ = db.upsert_pty_session(&record);
        });
        Ok(spawned.snapshot(false))
    }
}
