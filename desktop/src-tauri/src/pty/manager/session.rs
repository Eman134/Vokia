use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use portable_pty::{ChildKiller, MasterPty};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{
    Db, DbState, PersistedPtySession, PersistedPtyWorkspaceState,
};

use super::output_stream::OutputStream;
use super::super::session_resume::PtySessionDriver;

pub(super) const DEFAULT_COLS: u16 = 120;
pub(super) const DEFAULT_ROWS: u16 = 32;
pub(super) const READ_CHUNK_SIZE: usize = 8192;
pub(super) const MAX_REPLAY_BYTES: usize = 65_536;
pub(super) const FAST_RESUME_FAILURE_MS: u64 = 6_000;
pub(super) const SESSION_TRACKER_INTERVAL: Duration = Duration::from_secs(3);
const ESCAPE: char = '\x1b';
const BRACKETED_PASTE_START: &str = "\x1b[200~";
// Enter envia o texto e Ctrl+C o descarta.
const DRAFT_ENDINGS: [char; 2] = ['\r', '\x03'];
const MIN_COLS: u16 = 20;
const MAX_COLS: u16 = 400;
const MIN_ROWS: u16 = 5;
const MAX_ROWS: u16 = 200;

pub(super) fn clamp_size(cols: u16, rows: u16) -> (u16, u16) {
    (cols.clamp(MIN_COLS, MAX_COLS), rows.clamp(MIN_ROWS, MAX_ROWS))
}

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
    /// Programa a rodar no lugar do shell do sistema; só vale com o provedor `shell`.
    #[serde(default)]
    pub command: Option<String>,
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
    /// Processo fechado por ociosidade; volta sozinho ao ser usado.
    pub hibernated: bool,
    /// A CLI permite saber quando o turno terminou; sem isso o terminal nunca hiberna.
    pub can_hibernate: bool,
    pub keep_awake: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay_base64: Option<String>,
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

pub(super) struct PtyRuntime {
    // `None` depois de `close`: soltar o console é o que encerra a leitura e libera a thread e o conhost.
    pub(super) master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    pub(super) writer: Mutex<Box<dyn Write + Send>>,
    pub(super) killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    pub(super) alive: Arc<AtomicBool>,
    pub(super) exit_code: Arc<Mutex<Option<u32>>>,
    pub(super) spawned_at_ms: u64,
    pub(super) generation: u64,
    pub(super) fallback_attempted: bool,
    pub(super) pre_existing_ids: HashSet<String>,
}

impl PtyRuntime {
    /// Encerra o processo e fecha o console. Pode esperar o sistema: não chame na thread da interface.
    pub(super) fn close(&self) {
        self.kill();
        self.close_console();
    }

    pub(super) fn kill(&self) {
        self.alive.store(false, Ordering::SeqCst);
        let _ = self.killer.lock().unwrap_or_else(PoisonError::into_inner).kill();
    }

    pub(super) fn close_console(&self) {
        let console = self.master.lock().unwrap_or_else(PoisonError::into_inner).take();
        drop(console);
    }
}

pub(super) struct PtySessionMeta {
    pub(super) info: PtySessionInfo,
    pub(super) position: i64,
    pub(super) session_driver: Option<&'static dyn PtySessionDriver>,
    pub(super) storage_roots: Vec<PathBuf>,
    pub(super) updated_at: u64,
    // Fora do banco: retomado depois de reabrir o app, o terminal volta como shell.
    pub(super) launch_command: Option<String>,
}

pub(super) struct PtySession {
    pub(super) id: String,
    pub(super) meta: Mutex<PtySessionMeta>,
    pub(super) runtime: Mutex<Option<Arc<PtyRuntime>>>,
    pub(super) output: OutputStream,
    pub(super) hibernated: AtomicBool,
    pub(super) keep_awake: AtomicBool,
    pub(super) last_input_ms: AtomicU64,
    // Texto digitado e ainda não enviado: vive só no processo da CLI.
    pub(super) has_draft: AtomicBool,
}

/// Setas, foco e respostas automáticas do xterm são sequências de escape; só a colagem delimitada traz texto do usuário.
pub(super) fn is_typed_input(data: &str) -> bool {
    !data.starts_with(ESCAPE) || data.starts_with(BRACKETED_PASTE_START)
}

/// Evita iniciar o replay no meio de um caractere UTF-8 multi-byte ou sequência ANSI cortada.
pub(super) fn replay_safe_start(bytes: &[u8]) -> usize {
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
    pub(super) fn snapshot(&self, include_replay: bool) -> PtySessionInfo {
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
        info.hibernated = self.hibernated.load(Ordering::SeqCst);
        info.keep_awake = self.keep_awake.load(Ordering::SeqCst);
        if include_replay {
            let replay = self.output.replay();
            if !replay.is_empty() {
                info.replay_base64 = Some(BASE64.encode(&replay));
            }
        }
        info
    }

    pub(super) fn to_persisted(&self) -> PersistedPtySession {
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

    pub(super) fn replay_utf8(&self) -> String {
        String::from_utf8_lossy(&self.output.replay()).into_owned()
    }

    pub(super) fn note_input(&self, data: &str) {
        if !is_typed_input(data) {
            return;
        }
        self.last_input_ms.store(now_ms(), Ordering::SeqCst);
        self.has_draft.store(!data.ends_with(DRAFT_ENDINGS), Ordering::SeqCst);
    }
}

pub(super) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(super) fn with_app_db<R>(app: &AppHandle, f: impl FnOnce(&Db) -> R) -> Option<R> {
    app.try_state::<DbState>().and_then(|s| s.db().map(f))
}
