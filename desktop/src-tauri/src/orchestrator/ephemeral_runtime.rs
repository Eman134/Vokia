use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex as StdMutex, OnceLock};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::watch;

use crate::permissions::ExecutionMode;

const RUNTIME_STATE_FILE: &str = "runtime_state.json";
const APP_FOLDER: &str = "vokia";
const ROOMS_FOLDER: &str = "ephemeral";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InFlightEphemeralTurn {
    pub room_id: String,
    pub text: String,
    pub cwd_override: Option<String>,
    pub execution_mode: Option<ExecutionMode>,
}

#[derive(Default, Serialize, Deserialize)]
struct PersistedEphemeralRuntime {
    #[serde(default)]
    sessions: HashMap<String, String>,
    #[serde(default)]
    in_flight: HashMap<String, InFlightEphemeralTurn>,
}

#[derive(Default)]
pub(super) struct EphemeralRuntime {
    // Contador de paradas por thread: cada turno guarda o valor de quando começou e para quando ele muda.
    stops: StdMutex<HashMap<String, watch::Sender<u64>>>,
    sessions: StdMutex<HashMap<String, String>>,
    in_flight: StdMutex<HashMap<String, InFlightEphemeralTurn>>,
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

    fn persist(&self, app: &AppHandle) {
        let payload = PersistedEphemeralRuntime {
            sessions: self.sessions.lock().map(|m| m.clone()).unwrap_or_default(),
            in_flight: self.in_flight.lock().map(|m| m.clone()).unwrap_or_default(),
        };
        let folder = rooms_dir(app);
        let _ = std::fs::create_dir_all(&folder);
        if let Ok(json) = serde_json::to_string_pretty(&payload) {
            let _ = std::fs::write(folder.join(RUNTIME_STATE_FILE), json);
        }
    }

    fn load_from_disk(&self, app: &AppHandle) -> Vec<InFlightEphemeralTurn> {
        let Ok(raw) = std::fs::read_to_string(rooms_dir(app).join(RUNTIME_STATE_FILE)) else {
            return Vec::new();
        };
        let Ok(parsed) = serde_json::from_str::<PersistedEphemeralRuntime>(&raw) else {
            return Vec::new();
        };
        if let Ok(mut map) = self.sessions.lock() {
            map.extend(parsed.sessions);
        }
        let interrupted: Vec<InFlightEphemeralTurn> = parsed.in_flight.into_values().collect();
        if let Ok(mut map) = self.in_flight.lock() {
            map.clear();
        }
        self.persist(app);
        interrupted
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
        self.persist(app);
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
    if let Ok(mut map) = runtime.in_flight.lock() {
        map.remove(room_id);
    }
    runtime.persist(app);
}

pub(crate) fn has_ephemeral_session(room_id: &str, agent_id: &str) -> bool {
    EphemeralRuntime::global()
        .session_of(room_id, agent_id)
        .is_some()
}

pub(crate) fn mark_ephemeral_in_flight(app: &AppHandle, turn: InFlightEphemeralTurn) {
    let runtime = EphemeralRuntime::global();
    if let Ok(mut map) = runtime.in_flight.lock() {
        map.insert(turn.room_id.clone(), turn);
    }
    runtime.persist(app);
}

pub(crate) fn clear_ephemeral_in_flight(app: &AppHandle, room_id: &str) {
    let runtime = EphemeralRuntime::global();
    if let Ok(mut map) = runtime.in_flight.lock() {
        map.remove(room_id);
    }
    runtime.persist(app);
}

/// Restaura as sessões salvas e retoma os turnos de thread interrompidos ao reiniciar o app.
pub(crate) async fn restore_ephemeral_runtime(app: AppHandle) {
    let interrupted = EphemeralRuntime::global().load_from_disk(&app);
    for turn in interrupted {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = crate::commands::ephemeral::resume_interrupted_ephemeral_turn(handle, turn).await;
        });
    }
}
