use std::collections::HashSet;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};

use portable_pty::Child;
use tauri::{AppHandle, Emitter, Manager};

use crate::i18n::{self, locale_from_app};
use crate::providers::ProviderRegistry;
use crate::state::AppState;

use super::session::{
    now_ms, with_app_db, PtyExitEvent, PtyRuntime, PtySession, FAST_RESUME_FAILURE_MS,
    READ_CHUNK_SIZE,
};
use super::slot_spawn::SlotLaunchSpec;
use super::super::session_resume::is_missing_session_error;
use super::super::{PTY_EXIT_EVENT, PTY_SESSION_UPDATED_EVENT};

const RECENT_TAIL_BYTES: usize = 8192;

// Lê a saída do processo até ele sair; o fim decide entre avisar a saída e reabrir sem a sessão que sumiu.
pub(super) struct OutputPump {
    pub(super) app: AppHandle,
    pub(super) session: Arc<PtySession>,
    pub(super) runtime: Arc<PtyRuntime>,
    pub(super) session_id: String,
    pub(super) was_resumed: bool,
}

impl OutputPump {
    pub(super) fn start(self, reader: Box<dyn Read + Send>, child: Box<dyn Child + Send + Sync>) -> Result<(), String> {
        let self_app = self.app.clone();
        std::thread::Builder::new()
            .name(format!("vokia-pty-{}-{}", self.session_id, self.runtime.generation))
            .spawn(move || self.run(reader, child))
            .map(|_| ())
            .map_err(|e| {
                i18n::format(locale_from_app(&self_app), "pty.readerStartFailed", &[("error", &e.to_string())])
            })
    }

    fn run(self, reader: Box<dyn Read + Send>, mut child: Box<dyn Child + Send + Sync>) {
        let finished = AtomicBool::new(false);
        // O escopo só termina com o último lote entregue: a tela recebe toda a saída antes do aviso de encerramento.
        let (recent_tail, code) = std::thread::scope(|scope| {
            // O ConPTY só encerra a leitura quando é fechado, mesmo depois que o programa sai sozinho.
            let exit = scope.spawn(|| {
                let status = child.wait().ok();
                self.runtime.close_console();
                status.map(|status| status.exit_code())
            });
            scope.spawn(|| self.session.output.deliver_until(&finished));
            let tail = self.pump(reader);
            self.session.output.finish(&finished);
            (tail, exit.join().ok().flatten())
        });
        self.record_exit(code);
        if !self.is_current() {
            return;
        }
        if let Some(state) = self.app.try_state::<AppState>() {
            let mut claimed = HashSet::new();
            state.pty.refresh_single_session_id(&self.app, &self.session, &mut claimed);
            if self.resume_failed_fast(&recent_tail, code) && self.restart_fresh(&state) {
                return;
            }
        }
        let _ = self.app.emit(PTY_EXIT_EVENT, PtyExitEvent { id: self.session_id, exit_code: code });
    }

    fn pump(&self, mut reader: Box<dyn Read + Send>) -> Vec<u8> {
        let mut buf = [0u8; READ_CHUNK_SIZE];
        let mut recent_tail = Vec::<u8>::with_capacity(RECENT_TAIL_BYTES);
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            let chunk = &buf[..n];
            self.session.output.push(chunk);
            recent_tail.extend_from_slice(chunk);
            if recent_tail.len() > RECENT_TAIL_BYTES {
                let overflow = recent_tail.len() - RECENT_TAIL_BYTES;
                recent_tail.drain(..overflow);
            }
        }
        recent_tail
    }

    fn record_exit(&self, code: Option<u32>) {
        *self.runtime.exit_code.lock().unwrap_or_else(PoisonError::into_inner) = code;
        self.runtime.alive.store(false, Ordering::SeqCst);
    }

    // Runtime substituído (reinício ou fallback) já não fala por este slot.
    fn is_current(&self) -> bool {
        self.session
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_some_and(|current| current.generation == self.runtime.generation)
    }

    fn resume_failed_fast(&self, recent_tail: &[u8], code: Option<u32>) -> bool {
        let elapsed_ms = now_ms().saturating_sub(self.runtime.spawned_at_ms);
        self.was_resumed
            && !self.runtime.fallback_attempted
            && elapsed_ms <= FAST_RESUME_FAILURE_MS
            && code != Some(0)
            && is_missing_session_error(&String::from_utf8_lossy(recent_tail))
    }

    // A sessão retomada não existe mais no CLI: esquece o id e reabre o mesmo slot do zero, uma única vez.
    fn restart_fresh(&self, state: &AppState) -> bool {
        {
            let mut meta = self.session.meta.lock().unwrap_or_else(PoisonError::into_inner);
            meta.info.cli_session_id = None;
            meta.info.resumed = false;
            meta.updated_at = now_ms();
        }
        with_app_db(&self.app, |db| {
            let _ = db.update_pty_cli_session_id(&self.session_id, None, now_ms());
        });
        let Some(providers) = self.app.try_state::<ProviderRegistry>() else {
            return false;
        };
        let mut fresh_spec = SlotLaunchSpec::from_persisted(&self.session.to_persisted());
        fresh_spec.candidate_cli_session_id = None;
        fresh_spec.fallback_attempted = true;
        let context = super::super::initial_context::projects_context(
            &crate::commands::projects::list_projects_exec(&self.app).unwrap_or_default(),
        );
        let Ok(restarted) =
            state.pty.spawn_slot(&self.app, &providers, fresh_spec, context.as_deref(), Some(Arc::clone(&self.session)))
        else {
            return false;
        };
        let record = restarted.to_persisted();
        with_app_db(&self.app, |db| {
            let _ = db.upsert_pty_session(&record);
        });
        let _ = self.app.emit(PTY_SESSION_UPDATED_EVENT, restarted.snapshot(false));
        true
    }
}
