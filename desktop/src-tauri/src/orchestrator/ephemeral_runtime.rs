use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex as StdMutex, OnceLock};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::watch;

pub use crate::db::InFlightEphemeralTurn;
use crate::db::{Db, DbState, EPHEMERAL_RUN_INTERRUPTED, EPHEMERAL_RUN_RUNNING};

fn with_db<T>(app: &AppHandle, f: impl FnOnce(&Db) -> T) -> Option<T> {
    let state = app.try_state::<DbState>()?;
    let db = state.db()?;
    Some(f(db))
}

use super::ephemeral_progress::publish_interrupted_turns;

const RUNTIME_STATE_FILE: &str = "runtime_state.json";
const APP_FOLDER: &str = "vokia";
const ROOMS_FOLDER: &str = "ephemeral";

#[derive(Default, Serialize, Deserialize)]
struct PersistedEphemeralRuntime {
    #[serde(default)]
    sessions: HashMap<String, String>,
    // Campos legados migrados uma única vez para a tabela SQLite `ephemeral_runs`.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    in_flight: HashMap<String, InFlightEphemeralTurn>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    interrupted: HashMap<String, InFlightEphemeralTurn>,
}

#[derive(Default)]
pub(super) struct EphemeralRuntime {
    // Contador de paradas por thread: cada turno guarda o valor de quando começou e para quando ele muda.
    stops: StdMutex<HashMap<String, watch::Sender<u64>>>,
    sessions: StdMutex<HashMap<String, String>>,
}

// Sinal de parada de um envio: vale para o turno em curso, os ramos na fila e os saltos seguintes.
#[derive(Clone)]
pub(crate) struct RoomStop {
    signal: watch::Receiver<u64>,
    epoch: u64,
}

impl RoomStop {
    pub(crate) fn begin(room_id: &str) -> Self {
        let mut stops = EphemeralRuntime::global().stops.lock().unwrap_or_else(|e| e.into_inner());
        let signal = stops
            .entry(room_id.to_string())
            .or_insert_with(|| watch::Sender::new(0))
            .subscribe();
        let epoch = *signal.borrow();
        Self { signal, epoch }
    }

    pub(crate) fn is_stopped(&self) -> bool {
        *self.signal.borrow() != self.epoch
    }

    pub(super) async fn stopped(&self) {
        let mut signal = self.signal.clone();
        if signal.wait_for(|current| *current != self.epoch).await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

fn session_key(room_id: &str, agent_id: &str) -> String {
    format!("{room_id}::{agent_id}")
}

pub(crate) fn room_dir(app: &AppHandle, room_id: &str) -> PathBuf {
    rooms_dir(app).join(room_id)
}

fn rooms_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join(APP_FOLDER))
        .join(ROOMS_FOLDER)
}

impl EphemeralRuntime {
    pub(super) fn global() -> &'static Self {
        static RUNTIME: OnceLock<EphemeralRuntime> = OnceLock::new();
        RUNTIME.get_or_init(Self::default)
    }

    fn persist_sessions(&self, app: &AppHandle) {
        let payload = PersistedEphemeralRuntime {
            sessions: self.sessions.lock().map(|m| m.clone()).unwrap_or_default(),
            in_flight: HashMap::new(),
            interrupted: HashMap::new(),
        };
        let folder = rooms_dir(app);
        let _ = std::fs::create_dir_all(&folder);
        if let Ok(json) = serde_json::to_string_pretty(&payload) {
            let _ = std::fs::write(folder.join(RUNTIME_STATE_FILE), json);
        }
    }

    fn load_from_disk(&self, app: &AppHandle) {
        let Ok(raw) = std::fs::read_to_string(rooms_dir(app).join(RUNTIME_STATE_FILE)) else {
            return;
        };
        let Ok(parsed) = serde_json::from_str::<PersistedEphemeralRuntime>(&raw) else {
            return;
        };
        if let Ok(mut map) = self.sessions.lock() {
            map.extend(parsed.sessions);
        }
        let has_legacy_runs = !parsed.in_flight.is_empty() || !parsed.interrupted.is_empty();
        if has_legacy_runs {
            with_db(app, |db| {
                for turn in parsed.interrupted.into_values().chain(parsed.in_flight.into_values()) {
                    let _ = db.upsert_ephemeral_run(&turn, EPHEMERAL_RUN_INTERRUPTED);
                }
            });
            self.persist_sessions(app);
        }
    }

    pub(super) fn session_of(&self, room_id: &str, agent_id: &str) -> Option<String> {
        let key = session_key(room_id, agent_id);
        self.sessions
            .lock()
            .ok()
            .and_then(|map| map.get(&key).cloned())
    }

    pub(super) fn save_session(&self, app: &AppHandle, room_id: &str, agent_id: &str, session: String) {
        if let Ok(mut map) = self.sessions.lock() {
            map.insert(session_key(room_id, agent_id), session);
        }
        self.persist_sessions(app);
    }
}

// Devolve se havia um envio em andamento para parar.
pub(crate) fn stop_ephemeral_turn(room_id: &str) -> bool {
    let stops = EphemeralRuntime::global().stops.lock().unwrap_or_else(|e| e.into_inner());
    let Some(signal) = stops.get(room_id) else {
        return false;
    };
    let running = signal.receiver_count() > 0;
    signal.send_modify(|epoch| *epoch += 1);
    running
}

pub(crate) fn clear_ephemeral_sessions(app: &AppHandle, room_id: &str) {
    let runtime = EphemeralRuntime::global();
    let prefix = session_key(room_id, "");
    if let Ok(mut map) = runtime.sessions.lock() {
        map.retain(|key, _| !key.starts_with(&prefix));
    }
    with_db(app, |db| {
        let _ = db.delete_ephemeral_run(room_id);
    });
    runtime.persist_sessions(app);
}

pub(crate) fn has_ephemeral_session(room_id: &str, agent_id: &str) -> bool {
    EphemeralRuntime::global()
        .session_of(room_id, agent_id)
        .is_some()
}

pub(crate) fn mark_ephemeral_in_flight(app: &AppHandle, turn: InFlightEphemeralTurn) {
    with_db(app, |db| {
        let _ = db.upsert_ephemeral_run(&turn, EPHEMERAL_RUN_RUNNING);
    });
}

pub(crate) fn clear_ephemeral_in_flight(app: &AppHandle, room_id: &str) {
    with_db(app, |db| {
        let _ = db.delete_ephemeral_run(room_id);
    });
}

pub(crate) fn list_active_ephemeral_turns_state(app: &AppHandle) -> Vec<InFlightEphemeralTurn> {
    with_db(app, |db| db.list_ephemeral_runs(EPHEMERAL_RUN_RUNNING).ok())
        .flatten()
        .unwrap_or_default()
}

pub(crate) fn list_interrupted_ephemeral_turns_state(app: &AppHandle) -> Vec<InFlightEphemeralTurn> {
    with_db(app, |db| db.list_ephemeral_runs(EPHEMERAL_RUN_INTERRUPTED).ok())
        .flatten()
        .unwrap_or_default()
}

pub(crate) fn take_interrupted_ephemeral_turn(app: &AppHandle, room_id: &str) -> Option<InFlightEphemeralTurn> {
    with_db(app, |db| db.take_interrupted_ephemeral_run(room_id).ok())
        .flatten()
        .flatten()
}

pub(crate) fn discard_interrupted_ephemeral_turn(app: &AppHandle, room_id: &str) -> bool {
    with_db(app, |db| db.discard_interrupted_ephemeral_run(room_id).ok())
        .flatten()
        .unwrap_or(false)
}

/// Restaura as sessões salvas, importa turnos legados de runtime_state.json e mostra o que os turnos cortados já tinham feito.
pub(crate) async fn restore_ephemeral_runtime(app: AppHandle) {
    EphemeralRuntime::global().load_from_disk(&app);
    if let Some(db) = app.state::<DbState>().db() {
        publish_interrupted_turns(&app, db);
    }
}
