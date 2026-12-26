use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use portable_pty::PtySize;
use tauri::AppHandle;

use crate::i18n::{self, locale_from_app, Locale};
use crate::providers::{generic_pty_driver, pty_drivers};

use super::session::{clamp_size, now_ms, with_app_db, PtySession, PtySessionInfo};
use super::super::session_resume::{
    new_uuid_v4,
    PtySessionDriver,
};

/// Painel que recebe a saída de um terminal.
pub struct OutputScreen {
    pub window: String,
    pub channel_id: u32,
    pub visible: bool,
}

pub struct PtyManager {
    pub(super) sessions: Mutex<HashMap<String, Arc<PtySession>>>,
    pub(super) next_id: AtomicU64,
    pub(super) next_generation: AtomicU64,
    pub(super) restore_lock: Mutex<()>,
    pub(super) drivers: &'static [&'static dyn PtySessionDriver],
    pub(super) fallback_driver: &'static dyn PtySessionDriver,
}

impl Default for PtyManager {
    fn default() -> Self {
        Self::with_drivers(pty_drivers(), generic_pty_driver())
    }
}

impl PtyManager {
    pub fn with_drivers(
        drivers: &'static [&'static dyn PtySessionDriver],
        fallback_driver: &'static dyn PtySessionDriver,
    ) -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            next_generation: AtomicU64::new(1),
            restore_lock: Mutex::new(()),
            drivers,
            fallback_driver,
        }
    }

    pub(super) fn allocate_slot_id(&self) -> String {
        let seq = self.next_id.fetch_add(1, Ordering::SeqCst);
        match new_uuid_v4() {
            Ok(uuid) => format!("pty-{uuid}"),
            Err(_) => format!("pty-{}-{seq}", now_ms()),
        }
    }

    pub fn set_session_title(&self, app: &AppHandle, id: &str, title: &str) -> Result<(), String> {
        let clean = title.trim().to_string();
        let live_title = (!clean.is_empty()).then_some(clean);
        let updated_at = now_ms();
        if let Some(session) = self.get(id) {
            let mut meta = session.meta.lock().unwrap_or_else(PoisonError::into_inner);
            meta.info.live_title = live_title.clone();
            meta.updated_at = updated_at;
        }
        if let Some(res) = with_app_db(app, |db| {
            db.update_pty_live_title(id, live_title.as_deref(), updated_at)
                .map_err(|e| {
                    i18n::format(locale_from_app(app), "pty.titleSaveFailed", &[("id", id), ("error", &e.to_string())])
                })
        }) {
            res?;
        }
        Ok(())
    }

    pub fn write(&self, locale: Locale, id: &str, data: &str) -> Result<(), String> {
        let session = self.get(id).ok_or_else(|| terminal_not_found(locale, id))?;
        let runtime = session
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or_else(|| i18n::format(locale, "pty.notRunning", &[("id", id)]))?;
        session.note_input(data);
        let mut writer = runtime.writer.lock().unwrap_or_else(PoisonError::into_inner);
        writer
            .write_all(data.as_bytes())
            .and_then(|_| writer.flush())
            .map_err(|e| i18n::format(locale, "pty.writeFailed", &[("id", id), ("error", &e.to_string())]))
    }

    pub fn resize(&self, app: &AppHandle, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let locale = locale_from_app(app);
        let (cols, rows) = clamp_size(cols, rows);
        let session = self.get(id).ok_or_else(|| terminal_not_found(locale, id))?;
        {
            let mut meta = session.meta.lock().unwrap_or_else(PoisonError::into_inner);
            meta.info.cols = cols;
            meta.info.rows = rows;
            meta.updated_at = now_ms();
        }
        let runtime = session
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(rt) = runtime {
            if rt.alive.load(Ordering::SeqCst) {
                let console = rt.master.lock().unwrap_or_else(PoisonError::into_inner);
                let Some(console) = console.as_ref() else {
                    return Ok(());
                };
                console
                    .resize(PtySize {
                        rows,
                        cols,
                        pixel_width: 0,
                        pixel_height: 0,
                    })
                    .map_err(|e| {
                        i18n::format(locale, "pty.resizeFailed", &[("id", id), ("error", &e.to_string())])
                    })?;
            }
        }
        with_app_db(app, |db| {
            let _ = db.update_pty_dimensions(id, cols, rows, now_ms());
        });
        Ok(())
    }

    pub fn kill(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let session = {
            let mut map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            map.remove(id)
        };
        let existed_in_db = with_app_db(app, |db| {
            let had = db
                .load_pty_workspace()
                .ok()
                .is_some_and(|ws| ws.sessions.iter().any(|s| s.id == id));
            let _ = db.delete_pty_session(id);
            let _ = db.set_terminal_keep_awake(id, false);
            had
        })
        .unwrap_or(false);

        let Some(session) = session else {
            if existed_in_db {
                return Ok(());
            }
            return Err(terminal_not_found(locale_from_app(app), id));
        };
        if let Some(rt) = session
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            std::thread::spawn(move || rt.close());
        }
        Ok(())
    }

    pub fn list(&self, app: &AppHandle, include_replay: bool) -> Vec<PtySessionInfo> {
        self.refresh_session_ids(app);
        self.list_raw(include_replay)
    }

    pub fn list_raw(&self, include_replay: bool) -> Vec<PtySessionInfo> {
        let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        let mut items: Vec<(i64, PtySessionInfo)> = map
            .values()
            .map(|session| {
                let pos = session
                    .meta
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .position;
                (pos, session.snapshot(include_replay))
            })
            .collect();
        items.sort_by_key(|(pos, info)| (*pos, info.created_at));
        items.into_iter().map(|(_, info)| info).collect()
    }

    pub fn kill_all(&self) {
        let sessions: Vec<Arc<PtySession>> = {
            let mut map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            map.drain().map(|(_, v)| v).collect()
        };
        for session in sessions {
            if let Some(rt) = session
                .runtime
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()
            {
                rt.kill();
            }
        }
    }

    pub fn attach_output(
        &self,
        locale: Locale,
        id: &str,
        screen: OutputScreen,
        sink: impl Fn(Vec<u8>) -> bool + Send + 'static,
    ) -> Result<(), String> {
        let session = self.get(id).ok_or_else(|| terminal_not_found(locale, id))?;
        session.output.attach(&screen.window, screen.channel_id, screen.visible, Box::new(sink));
        Ok(())
    }

    // Terminal já fechado não tem mais telas: soltar, mostrar ou confirmar nele não é erro.
    pub fn detach_output(&self, id: &str, channel_id: u32) {
        if let Some(session) = self.get(id) {
            session.output.detach(channel_id);
        }
    }

    pub fn set_output_visible(&self, id: &str, channel_id: u32, visible: bool) {
        if let Some(session) = self.get(id) {
            session.output.set_visible(channel_id, visible);
        }
    }

    pub fn ack_output(&self, id: &str, channel_id: u32, bytes: usize) {
        if let Some(session) = self.get(id) {
            session.output.ack(channel_id, bytes);
        }
    }

    pub(super) fn get(&self, id: &str) -> Option<Arc<PtySession>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner).get(id).cloned()
    }
}

pub(super) fn terminal_not_found(locale: Locale, id: &str) -> String {
    i18n::format(locale, "pty.notFound", &[("id", id)])
}
