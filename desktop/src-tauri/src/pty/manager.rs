use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use portable_pty::{native_pty_system, Child, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use super::command_builder::{
    build_pty_command, parse_provider_program, resolve_provider_command_with_driver,
    resolve_shell_command, PtySessionMode, SHELL_PROVIDER_ID,
};
use super::session_resume::{
    discover_session_id, extract_resume_session_id_from_output, is_missing_session_error,
    new_uuid_v4, resolve_driver, session_exists_on_disk, snapshot_existing_session_ids,
    PtySessionDriver,
};
use super::{PTY_EXIT_EVENT, PTY_OUTPUT_EVENT, PTY_SESSION_UPDATED_EVENT};
use crate::db::{
    Db, DbState, PersistedPtySession, PersistedPtyWorkspaceState, DEFAULT_DOCK_FRACTION,
    LAYOUT_AUTO, LAYOUT_COLUMNS, MAX_DOCK_FRACTION, MIN_DOCK_FRACTION,
};
use crate::provider_env;
use crate::providers::{generic_pty_driver, pty_drivers, ProviderRegistry};

const DEFAULT_COLS: u16 = 120;
const DEFAULT_ROWS: u16 = 32;
const READ_CHUNK_SIZE: usize = 8192;
const MAX_REPLAY_BYTES: usize = 65_536;
const FAST_RESUME_FAILURE_MS: u64 = 6_000;
const SESSION_TRACKER_INTERVAL: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtySpawnRequest {
    pub provider_id: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub cols: Option<u16>,
    #[serde(default)]
    pub rows: Option<u16>,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PtySessionInfo {
    pub id: String,
    pub provider_id: String,
    pub provider_label: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub command: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_title: Option<String>,
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
    pub pid: Option<u32>,
    pub alive: bool,
    pub exit_code: Option<u32>,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli_session_id: Option<String>,
    pub resumed: bool,
    pub resumable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay_base64: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyOutputEvent {
    pub id: String,
    pub data_base64: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyExitEvent {
    pub id: String,
    pub exit_code: Option<u32>,
}

pub type PtyWorkspaceState = PersistedPtyWorkspaceState;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyWorkspaceStateUpdate {
    #[serde(default)]
    pub workspace_open: Option<bool>,
    #[serde(default)]
    pub dock_mode: Option<bool>,
    #[serde(default)]
    pub dock_fraction: Option<f64>,
    #[serde(default)]
    pub layout_mode: Option<String>,
    #[serde(default)]
    pub focused_id: Option<Option<String>>,
    #[serde(default)]
    pub zoomed_id: Option<Option<String>>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyWorkspaceSnapshot {
    pub state: PersistedPtyWorkspaceState,
    pub sessions: Vec<PtySessionInfo>,
    pub pending_sessions: Vec<PersistedPtySession>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyRestoreWorkspaceResult {
    pub sessions: Vec<PtySessionInfo>,
    pub errors: Vec<String>,
}

struct PtyRuntime {
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
    alive: Arc<AtomicBool>,
    exit_code: Arc<Mutex<Option<u32>>>,
    spawned_at_ms: u64,
    generation: u64,
    fallback_attempted: bool,
    pre_existing_ids: HashSet<String>,
}

struct PtySessionMeta {
    info: PtySessionInfo,
    position: i64,
    session_driver: Option<&'static dyn PtySessionDriver>,
    storage_roots: Vec<PathBuf>,
    updated_at: u64,
}

struct PtySession {
    id: String,
    meta: Mutex<PtySessionMeta>,
    runtime: Mutex<Option<Arc<PtyRuntime>>>,
    replay: Arc<Mutex<VecDeque<u8>>>,
}

/// Evita iniciar o replay no meio de um caractere UTF-8 multi-byte ou sequência ANSI cortada.
fn replay_safe_start(bytes: &[u8]) -> usize {
    let mut start = 0;
    if bytes.len() >= MAX_REPLAY_BYTES {
        if let Some(pos) = bytes.iter().take(512).position(|&b| b == b'\n') {
            start = pos + 1;
        }
    }
    while start < bytes.len() && (bytes[start] & 0b1100_0000) == 0b1000_0000 {
        start += 1;
    }
    start
}

impl PtySession {
    fn snapshot(&self, include_replay: bool) -> PtySessionInfo {
        let mut info = self
            .meta
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .info
            .clone();
        let runtime = self
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(rt) = runtime {
            info.alive = rt.alive.load(Ordering::SeqCst);
            info.exit_code = *rt.exit_code.lock().unwrap_or_else(PoisonError::into_inner);
        } else {
            info.alive = false;
        }
        if include_replay {
            let guard = self.replay.lock().unwrap_or_else(PoisonError::into_inner);
            if !guard.is_empty() {
                let bytes: Vec<u8> = guard.iter().copied().collect();
                let start = replay_safe_start(&bytes);
                info.replay_base64 = Some(BASE64.encode(&bytes[start..]));
            }
        }
        info
    }

    fn to_persisted(&self) -> PersistedPtySession {
        let meta = self.meta.lock().unwrap_or_else(PoisonError::into_inner);
        PersistedPtySession {
            id: self.id.clone(),
            position: meta.position,
            provider_id: meta.info.provider_id.clone(),
            model: meta.info.model.clone(),
            effort: meta.info.effort.clone(),
            cwd: meta.info.cwd.clone(),
            title: meta.info.title.clone(),
            live_title: meta.info.live_title.clone(),
            cli_session_id: meta.info.cli_session_id.clone(),
            cols: meta.info.cols,
            rows: meta.info.rows,
            created_at: meta.info.created_at,
            updated_at: meta.updated_at,
        }
    }

    fn replay_utf8(&self) -> String {
        let guard = self.replay.lock().unwrap_or_else(PoisonError::into_inner);
        let bytes: Vec<u8> = guard.iter().copied().collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

pub struct PtyManager {
    sessions: Mutex<HashMap<String, Arc<PtySession>>>,
    next_id: AtomicU64,
    next_generation: AtomicU64,
    restore_lock: Mutex<()>,
    drivers: &'static [&'static dyn PtySessionDriver],
    fallback_driver: &'static dyn PtySessionDriver,
}

impl Default for PtyManager {
    fn default() -> Self {
        Self::with_drivers(pty_drivers(), generic_pty_driver())
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn with_app_db<R>(app: &AppHandle, f: impl FnOnce(&Db) -> R) -> Option<R> {
    app.try_state::<DbState>().and_then(|s| s.db().map(f))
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

    fn allocate_slot_id(&self) -> String {
        let seq = self.next_id.fetch_add(1, Ordering::SeqCst);
        match new_uuid_v4() {
            Ok(uuid) => format!("pty-{uuid}"),
            Err(_) => format!("pty-{}-{seq}", now_ms()),
        }
    }

    pub fn spawn(
        &self,
        app: &AppHandle,
        providers: &ProviderRegistry,
        req: PtySpawnRequest,
        initial_context: Option<&str>,
    ) -> Result<PtySessionInfo, String> {
        let provider_id = req.provider_id.trim().to_string();
        if provider_id.is_empty() {
            return Err("Provedor não informado para abrir terminal.".to_string());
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

    pub fn resume_session(
        &self,
        app: &AppHandle,
        providers: &ProviderRegistry,
        id: &str,
        initial_context: Option<&str>,
    ) -> Result<PtySessionInfo, String> {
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
            if is_alive {
                return Ok(session.snapshot(false));
            }
            let persisted = session.to_persisted();
            let spec = SlotLaunchSpec::from_persisted(&persisted);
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
            .ok_or_else(|| format!("Terminal não encontrado: {id}"))?;
        let spec = SlotLaunchSpec::from_persisted(&saved);
        let spawned = self.spawn_slot(app, providers, spec, initial_context, None)?;
        let record = spawned.to_persisted();
        with_app_db(app, |db| {
            let _ = db.upsert_pty_session(&record);
        });
        Ok(spawned.snapshot(false))
    }

    pub fn save_workspace_state(
        &self,
        app: &AppHandle,
        patch: PtyWorkspaceStateUpdate,
    ) -> Result<PtyWorkspaceState, String> {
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
                .map_err(|e| format!("Falha ao salvar estado do workspace de terminais: {e}"))
        }) else {
            return Ok(PersistedPtyWorkspaceState::default());
        };
        result
    }

    pub fn set_session_title(&self, app: &AppHandle, id: &str, title: &str) -> Result<(), String> {
        let clean = title.trim().to_string();
        let live_title = (!clean.is_empty()).then_some(clean);
        let updated_at = now_ms();
        if let Ok(session) = self.get(id) {
            let mut meta = session.meta.lock().unwrap_or_else(PoisonError::into_inner);
            meta.info.live_title = live_title.clone();
            meta.updated_at = updated_at;
        }
        if let Some(res) = with_app_db(app, |db| {
            db.update_pty_live_title(id, live_title.as_deref(), updated_at)
                .map_err(|e| format!("Falha ao salvar título do terminal {id}: {e}"))
        }) {
            res?;
        }
        Ok(())
    }

    pub fn write(&self, id: &str, data: &str) -> Result<(), String> {
        let session = self.get(id)?;
        let runtime = session
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or_else(|| format!("Terminal {id} não está em execução."))?;
        let mut writer = runtime.writer.lock().unwrap_or_else(PoisonError::into_inner);
        writer
            .write_all(data.as_bytes())
            .and_then(|_| writer.flush())
            .map_err(|e| format!("Falha ao escrever no terminal {id}: {e}"))
    }

    pub fn resize(&self, app: &AppHandle, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let cols = cols.clamp(20, 400);
        let rows = rows.clamp(5, 200);
        let session = self.get(id)?;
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
                let master = rt.master.lock().unwrap_or_else(PoisonError::into_inner);
                master
                    .resize(PtySize {
                        rows,
                        cols,
                        pixel_width: 0,
                        pixel_height: 0,
                    })
                    .map_err(|e| format!("Falha ao redimensionar terminal {id}: {e}"))?;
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
            had
        })
        .unwrap_or(false);

        let Some(session) = session else {
            if existed_in_db {
                return Ok(());
            }
            return Err(format!("Terminal não encontrado: {id}"));
        };
        if let Some(rt) = session
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            rt.alive.store(false, Ordering::SeqCst);
            std::thread::spawn(move || {
                let _ = rt.child.lock().unwrap_or_else(PoisonError::into_inner).kill();
                drop(rt);
            });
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
        if let Some(Ok(ws)) = with_app_db(app, |db| db.load_pty_workspace()) {
            for saved in ws.sessions {
                if let Some(cid) = saved.cli_session_id {
                    claimed.insert(cid);
                }
            }
        }

        for session in sessions {
            self.refresh_single_session_id(app, &session, &mut claimed);
        }
    }

    fn refresh_single_session_id(
        &self,
        app: &AppHandle,
        session: &Arc<PtySession>,
        claimed: &mut HashSet<String>,
    ) {
        let (driver, roots, cwd, current_cli_id) = {
            let meta = session.meta.lock().unwrap_or_else(PoisonError::into_inner);
            (
                meta.session_driver,
                meta.storage_roots.clone(),
                meta.info.cwd.clone(),
                meta.info.cli_session_id.clone(),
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
        let (spawned_at_ms, pre_existing) = match runtime {
            Some(rt) => (rt.spawned_at_ms, rt.pre_existing_ids.clone()),
            None => (0, HashSet::new()),
        };

        let replay_text = session.replay_utf8();
        if let Some(parsed_id) = extract_resume_session_id_from_output(driver, &replay_text) {
            if current_cli_id.as_deref() != Some(parsed_id.as_str())
                && session_exists_on_disk(driver, &roots, &parsed_id, &cwd)
            {
                self.commit_cli_session_id(app, session, &parsed_id, claimed);
                return;
            }
        }

        if current_cli_id.is_none() || driver.rechecks_for_newer_session() {
            if let Some(found) = discover_session_id(
                driver,
                &roots,
                &cwd,
                spawned_at_ms,
                &pre_existing,
                claimed,
            ) {
                if current_cli_id.as_deref() != Some(found.as_str()) {
                    self.commit_cli_session_id(app, session, &found, claimed);
                }
            }
        }
    }

    fn commit_cli_session_id(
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
                rt.alive.store(false, Ordering::SeqCst);
                let _ = rt.child.lock().unwrap_or_else(PoisonError::into_inner).kill();
            }
        }
    }

    fn spawn_slot(
        &self,
        app: &AppHandle,
        providers: &ProviderRegistry,
        spec: SlotLaunchSpec,
        initial_context: Option<&str>,
        reuse_session: Option<Arc<PtySession>>,
    ) -> Result<Arc<PtySession>, String> {
        let cwd_trim = spec.cwd.as_deref().map(str::trim).unwrap_or("");
        let cwd_path = (!cwd_trim.is_empty()).then(|| PathBuf::from(cwd_trim));
        let cwd_display = cwd_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        let (resolved, storage_roots) = if spec.provider_id.eq_ignore_ascii_case(SHELL_PROVIDER_ID) {
            (resolve_shell_command(), Vec::new())
        } else {
            let config = providers
                .get(&spec.provider_id)
                .map_err(|e| format!("Provedor inválido ({}): {e}", spec.provider_id))?;
            let (program, _) = parse_provider_program(&config);
            let driver = resolve_driver(
                self.drivers,
                self.fallback_driver,
                &config.id,
                config.protocol,
                &program,
            );
            let env_map = provider_env::global_provider_env_map(&config.id);
            let roots = driver.storage_roots(&env_map);

            let can_resume = match spec.candidate_cli_session_id.as_deref() {
                Some(candidate) => session_exists_on_disk(driver, &roots, candidate, &cwd_display),
                None => false,
            };

            let generated_fresh_id = if !can_resume && driver.supports_preassigned_session_id() {
                new_uuid_v4().ok()
            } else {
                None
            };

            let mode = match (can_resume, spec.candidate_cli_session_id.as_deref()) {
                (true, Some(candidate)) => PtySessionMode::Resume {
                    session_id: candidate,
                },
                _ => PtySessionMode::Fresh {
                    assigned_session_id: generated_fresh_id.as_deref(),
                },
            };

            let resolved = resolve_provider_command_with_driver(
                &config,
                driver,
                spec.model.as_deref(),
                spec.effort.as_deref(),
                initial_context,
                mode,
            );
            (resolved, roots)
        };

        let pre_existing_ids = match (resolved.session_driver, resolved.resumed) {
            (Some(driver), false) => {
                snapshot_existing_session_ids(driver, &storage_roots, &cwd_display)
            }
            _ => HashSet::new(),
        };

        let cols = spec.cols.unwrap_or(DEFAULT_COLS).clamp(20, 400);
        let rows = spec.rows.unwrap_or(DEFAULT_ROWS).clamp(5, 200);

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Falha ao abrir PTY: {e}"))?;

        let cmd = build_pty_command(&resolved, cwd_path.as_deref());
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("Falha ao iniciar '{}': {e}", resolved.display_command))?;
        let pid = child.process_id();

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("Falha ao abrir leitura do PTY: {e}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("Falha ao abrir escrita do PTY: {e}"))?;

        drop(pair.slave);

        let spawned_at_ms = now_ms();
        let generation = self.next_generation.fetch_add(1, Ordering::SeqCst);
        let title = spec
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| resolved.display_command.clone());
        let resumable = resolved
            .session_driver
            .is_some_and(|d| d.supports_session_resume());

        let info = PtySessionInfo {
            id: spec.id.clone(),
            provider_id: spec.provider_id,
            provider_label: resolved.provider_label,
            model: resolved.model_label,
            effort: spec.effort.filter(|e| !e.trim().is_empty()),
            command: resolved.display_command,
            title,
            live_title: spec.live_title,
            cwd: cwd_display,
            cols,
            rows,
            pid,
            alive: true,
            exit_code: None,
            created_at: spec.created_at,
            cli_session_id: resolved.cli_session_id,
            resumed: resolved.resumed,
            resumable,
            replay_base64: None,
        };

        let alive = Arc::new(AtomicBool::new(true));
        let exit_code = Arc::new(Mutex::new(None));
        let runtime = Arc::new(PtyRuntime {
            master: Mutex::new(pair.master),
            writer: Mutex::new(writer),
            child: Arc::new(Mutex::new(child)),
            alive: Arc::clone(&alive),
            exit_code: Arc::clone(&exit_code),
            spawned_at_ms,
            generation,
            fallback_attempted: spec.fallback_attempted,
            pre_existing_ids,
        });

        let session = if let Some(existing) = reuse_session {
            {
                let mut meta = existing.meta.lock().unwrap_or_else(PoisonError::into_inner);
                meta.info = info;
                meta.session_driver = resolved.session_driver;
                meta.storage_roots = storage_roots;
                meta.updated_at = spawned_at_ms;
            }
            {
                let mut rt_slot = existing
                    .runtime
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if let Some(old_rt) = rt_slot.take() {
                    old_rt.alive.store(false, Ordering::SeqCst);
                    let _ = old_rt
                        .child
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .kill();
                }
                *rt_slot = Some(Arc::clone(&runtime));
            }
            existing
        } else {
            let created = Arc::new(PtySession {
                id: spec.id.clone(),
                meta: Mutex::new(PtySessionMeta {
                    info,
                    position: spec.position,
                    session_driver: resolved.session_driver,
                    storage_roots,
                    updated_at: spawned_at_ms,
                }),
                runtime: Mutex::new(Some(Arc::clone(&runtime))),
                replay: Arc::new(Mutex::new(VecDeque::with_capacity(4096))),
            });
            let mut map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            map.insert(spec.id.clone(), Arc::clone(&created));
            created
        };

        let app_handle = app.clone();
        let session_ref = Arc::clone(&session);
        let runtime_ref = Arc::clone(&runtime);
        let replay_ref = Arc::clone(&session.replay);
        let session_id = spec.id;
        let was_resumed = resolved.resumed;

        std::thread::Builder::new()
            .name(format!("vokia-pty-{session_id}-{generation}"))
            .spawn(move || {
                let mut buf = [0u8; READ_CHUNK_SIZE];
                let mut recent_tail = Vec::<u8>::with_capacity(4096);
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            let chunk = &buf[..n];
                            {
                                let mut ring = replay_ref
                                    .lock()
                                    .unwrap_or_else(PoisonError::into_inner);
                                for &b in chunk {
                                    if ring.len() >= MAX_REPLAY_BYTES {
                                        ring.pop_front();
                                    }
                                    ring.push_back(b);
                                }
                            }
                            recent_tail.extend_from_slice(chunk);
                            if recent_tail.len() > 8192 {
                                let overflow = recent_tail.len() - 8192;
                                recent_tail.drain(..overflow);
                            }
                            let _ = app_handle.emit(
                                PTY_OUTPUT_EVENT,
                                PtyOutputEvent {
                                    id: session_id.clone(),
                                    data_base64: BASE64.encode(chunk),
                                },
                            );
                        }
                        Err(_) => break,
                    }
                }

                let code = runtime_ref
                    .child
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .wait()
                    .ok()
                    .map(|status| status.exit_code());
                *runtime_ref
                    .exit_code
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = code;
                runtime_ref.alive.store(false, Ordering::SeqCst);

                let is_current = session_ref
                    .runtime
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .as_ref()
                    .is_some_and(|cur| cur.generation == generation);
                if !is_current {
                    return;
                }

                if let Some(state) = app_handle.try_state::<crate::state::AppState>() {
                    let mut claimed = HashSet::new();
                    state
                        .pty
                        .refresh_single_session_id(&app_handle, &session_ref, &mut claimed);

                    let elapsed_ms = now_ms().saturating_sub(runtime_ref.spawned_at_ms);
                    let tail_text = String::from_utf8_lossy(&recent_tail);
                    if was_resumed
                        && !runtime_ref.fallback_attempted
                        && elapsed_ms <= FAST_RESUME_FAILURE_MS
                        && code != Some(0)
                        && is_missing_session_error(&tail_text)
                    {
                        {
                            let mut meta = session_ref
                                .meta
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner);
                            meta.info.cli_session_id = None;
                            meta.info.resumed = false;
                            meta.updated_at = now_ms();
                        }
                        with_app_db(&app_handle, |db| {
                            let _ = db.update_pty_cli_session_id(&session_id, None, now_ms());
                        });
                        if let Some(providers) = app_handle.try_state::<ProviderRegistry>() {
                            let persisted = session_ref.to_persisted();
                            let mut fresh_spec = SlotLaunchSpec::from_persisted(&persisted);
                            fresh_spec.candidate_cli_session_id = None;
                            fresh_spec.fallback_attempted = true;
                            let context = super::initial_context::projects_context(
                                &crate::commands::projects::list_projects_exec(&app_handle)
                                    .unwrap_or_default(),
                            );
                            if let Ok(restarted) = state.pty.spawn_slot(
                                &app_handle,
                                &providers,
                                fresh_spec,
                                context.as_deref(),
                                Some(Arc::clone(&session_ref)),
                            ) {
                                let record = restarted.to_persisted();
                                with_app_db(&app_handle, |db| {
                                    let _ = db.upsert_pty_session(&record);
                                });
                                let _ = app_handle
                                    .emit(PTY_SESSION_UPDATED_EVENT, restarted.snapshot(false));
                                return;
                            }
                        }
                    }
                }

                let _ = app_handle.emit(
                    PTY_EXIT_EVENT,
                    PtyExitEvent {
                        id: session_id,
                        exit_code: code,
                    },
                );
            })
            .map_err(|e| format!("Falha ao iniciar leitor do PTY: {e}"))?;

        Ok(session)
    }

    fn get(&self, id: &str) -> Result<Arc<PtySession>, String> {
        let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        map.get(id)
            .cloned()
            .ok_or_else(|| format!("Terminal não encontrado: {id}"))
    }
}

struct SlotLaunchSpec {
    id: String,
    position: i64,
    provider_id: String,
    model: Option<String>,
    effort: Option<String>,
    cwd: Option<String>,
    cols: Option<u16>,
    rows: Option<u16>,
    title: Option<String>,
    live_title: Option<String>,
    candidate_cli_session_id: Option<String>,
    created_at: u64,
    fallback_attempted: bool,
}

impl SlotLaunchSpec {
    fn from_persisted(saved: &PersistedPtySession) -> Self {
        Self {
            id: saved.id.clone(),
            position: saved.position,
            provider_id: saved.provider_id.clone(),
            model: (!saved.model.trim().is_empty()).then(|| saved.model.clone()),
            effort: saved.effort.clone(),
            cwd: (!saved.cwd.trim().is_empty()).then(|| saved.cwd.clone()),
            cols: Some(saved.cols),
            rows: Some(saved.rows),
            title: (!saved.title.trim().is_empty()).then(|| saved.title.clone()),
            live_title: saved.live_title.clone(),
            candidate_cli_session_id: saved.cli_session_id.clone(),
            created_at: saved.created_at,
            fallback_attempted: false,
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pty::command_builder::{build_pty_command, ResolvedPtyCommand};
    use std::collections::BTreeMap;

    #[test]
    fn pty_manager_starts_empty_and_rejects_unknown_session() {
        let manager = PtyManager::default();
        assert!(manager.list_raw(false).is_empty());
        assert!(manager.write("pty-999", "hi").is_err());
        assert!(!manager.has_live_trackable_sessions());
    }

    #[test]
    #[ignore = "requer sessão desktop interativa para ConPTY no Windows"]
    fn spawns_real_pty_process_and_reads_output() {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("openpty deve funcionar no SO atual");

        #[cfg(windows)]
        let resolved = ResolvedPtyCommand {
            program: "cmd.exe".to_string(),
            args: Vec::new(),
            display_command: "cmd.exe".to_string(),
            provider_label: "cmd".to_string(),
            model_label: "cmd".to_string(),
            env: BTreeMap::new(),
            session_driver: None,
            cli_session_id: None,
            resumed: false,
        };

        #[cfg(not(windows))]
        let resolved = ResolvedPtyCommand {
            program: "/bin/sh".to_string(),
            args: Vec::new(),
            display_command: "sh".to_string(),
            provider_label: "sh".to_string(),
            model_label: "sh".to_string(),
            env: BTreeMap::new(),
            session_driver: None,
            cli_session_id: None,
            resumed: false,
        };

        let cmd = build_pty_command(&resolved, None);
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .expect("subprocesso PTY deve iniciar");
        drop(pair.slave);
        let mut writer = pair.master.take_writer().expect("writer PTY");

        let mut reader = pair.master.try_clone_reader().expect("reader PTY");
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            let mut buf = [0u8; 1024];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let text = String::from_utf8_lossy(&buf[..n]).to_string();
                let _ = tx.send(text);
            }
        });

        writer
            .write_all(b"echo VOKIA_PTY_OK\r\nexit\r\n")
            .expect("escrever no PTY");
        writer.flush().expect("flush no PTY");

        let mut collected = String::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !collected.contains("VOKIA_PTY_OK") {
            let Some(remaining) = deadline.checked_duration_since(std::time::Instant::now()) else {
                break;
            };
            match rx.recv_timeout(remaining) {
                Ok(chunk) => collected.push_str(&chunk),
                Err(_) => break,
            }
        }
        let status = child.wait().expect("aguardar saída do processo PTY");
        assert!(status.success(), "processo PTY deve terminar com sucesso");
        assert!(
            collected.contains("VOKIA_PTY_OK"),
            "saída do PTY deveria conter VOKIA_PTY_OK, recebeu: {collected:?}"
        );
        drop(writer);
        std::mem::forget(pair.master);
    }

    #[test]
    fn replay_safe_start_skips_utf8_continuation_and_wrapped_partial_line() {
        // Simula buffer cortado no meio de um caractere UTF-8 multi-byte ('📁' = F0 9F 93 81).
        let broken = [0x9F, 0x93, 0x81, b'a', b'b'];
        assert_eq!(replay_safe_start(&broken), 3);

        // Quando o ring buffer atingiu MAX_REPLAY_BYTES, avança para depois do primeiro '\n'.
        let mut wrapped = vec![b'x'; MAX_REPLAY_BYTES];
        wrapped[10] = b'\n';
        wrapped[11] = b'y';
        assert_eq!(replay_safe_start(&wrapped), 11);
    }
}
