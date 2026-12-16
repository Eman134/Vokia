use std::collections::{HashSet, VecDeque};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use portable_pty::{Child, MasterPty};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{
    Db, DbState, PersistedPtySession, PersistedPtyWorkspaceState,
};

use super::super::session_resume::PtySessionDriver;

pub(super) const DEFAULT_COLS: u16 = 120;
pub(super) const DEFAULT_ROWS: u16 = 32;
pub(super) const READ_CHUNK_SIZE: usize = 8192;
pub(super) const MAX_REPLAY_BYTES: usize = 65_536;
pub(super) const FAST_RESUME_FAILURE_MS: u64 = 6_000;
pub(super) const SESSION_TRACKER_INTERVAL: Duration = Duration::from_secs(3);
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

pub(super) struct PtyRuntime {
    pub(super) master: Mutex<Box<dyn MasterPty + Send>>,
    pub(super) writer: Mutex<Box<dyn Write + Send>>,
    pub(super) child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
    pub(super) alive: Arc<AtomicBool>,
    pub(super) exit_code: Arc<Mutex<Option<u32>>>,
    pub(super) spawned_at_ms: u64,
    pub(super) generation: u64,
    pub(super) fallback_attempted: bool,
    pub(super) pre_existing_ids: HashSet<String>,
}

pub(super) struct PtySessionMeta {
    pub(super) info: PtySessionInfo,
    pub(super) position: i64,
    pub(super) session_driver: Option<&'static dyn PtySessionDriver>,
    pub(super) storage_roots: Vec<PathBuf>,
    pub(super) updated_at: u64,
}

pub(super) struct PtySession {
    pub(super) id: String,
    pub(super) meta: Mutex<PtySessionMeta>,
    pub(super) runtime: Mutex<Option<Arc<PtyRuntime>>>,
    pub(super) replay: Arc<Mutex<VecDeque<u8>>>,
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
        let guard = self.replay.lock().unwrap_or_else(PoisonError::into_inner);
        let bytes: Vec<u8> = guard.iter().copied().collect();
        String::from_utf8_lossy(&bytes).into_owned()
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
