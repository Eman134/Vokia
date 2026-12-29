use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::{mpsc, watch, Mutex as AsyncMutex, OwnedMutexGuard};

use crate::claude::TurnUsage;
pub use crate::db::InFlightEphemeralTurn;
use crate::db::{Db, DbState, EPHEMERAL_RUN_INTERRUPTED, EPHEMERAL_RUN_RUNNING};

fn with_db<T>(app: &AppHandle, f: impl FnOnce(&Db) -> T) -> Option<T> {
    let state = app.try_state::<DbState>()?;
    let db = state.db()?;
    Some(f(db))
}

use super::ephemeral_progress::publish_interrupted_turns;
use super::ephemeral_segment::RoomSegment;
use super::session_policy::ContextLoad;

const RUNTIME_STATE_FILE: &str = "runtime_state.json";
const RUNTIME_STATE_STAGED: &str = "runtime_state.json.tmp";
const APP_FOLDER: &str = "vokia";
const ROOMS_FOLDER: &str = "ephemeral";

// O quanto a sessão de um agente na thread já acumulou; decide quando ela recomeça.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct SessionLoad {
    pub(super) turns: u32,
    pub(super) tokens: u64,
    #[serde(default)]
    pub(super) window: Option<u64>,
}

impl SessionLoad {
    pub(super) fn after_turn(previous: Option<Self>, usage: Option<&TurnUsage>) -> Self {
        let previous = previous.unwrap_or_default();
        let context = usage.map(ContextLoad::from_usage).unwrap_or_default();
        Self {
            turns: previous.turns + 1,
            tokens: if context.tokens > 0 { context.tokens } else { previous.tokens },
            window: context.window.or(previous.window),
        }
    }

    pub(super) fn context(&self) -> ContextLoad {
        ContextLoad { tokens: self.tokens, window: self.window }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct PersistedEphemeralRuntime {
    #[serde(default)]
    sessions: HashMap<String, String>,
    #[serde(default)]
    loads: HashMap<String, SessionLoad>,
    // Campos legados migrados uma única vez para a tabela SQLite `ephemeral_runs`.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    in_flight: HashMap<String, InFlightEphemeralTurn>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    interrupted: HashMap<String, InFlightEphemeralTurn>,
}

struct ActiveSteer {
    id: u64,
    target: SteerTarget,
}

// Instância rodando na thread, que pode receber uma mensagem sem esperar o fim do turno.
#[derive(Clone)]
pub(crate) struct SteerTarget {
    pub(crate) segment: RoomSegment,
    sender: mpsc::UnboundedSender<String>,
}

impl SteerTarget {
    pub(crate) fn send(&self, message: String) -> bool {
        self.sender.send(message).is_ok()
    }
}

#[derive(Default)]
pub(super) struct EphemeralRuntime {
    // Contador de paradas por thread: cada turno guarda o valor de quando começou e para quando ele muda.
    stops: StdMutex<HashMap<String, watch::Sender<u64>>>,
    // Serializa turnos na mesma thread: duas respostas ou envios nunca executam duas instâncias simultâneas.
    room_locks: StdMutex<HashMap<String, Arc<AsyncMutex<()>>>>,
    sessions: StdMutex<HashMap<String, String>>,
    loads: StdMutex<HashMap<String, SessionLoad>>,
    active_steers: StdMutex<HashMap<String, Vec<ActiveSteer>>>,
}

static NEXT_STEER_ID: AtomicU64 = AtomicU64::new(1);

// Mantém a instância rodando visível para envio imediato (steer) enquanto o turno estiver ativo.
pub(crate) struct EphemeralSteerGuard {
    room_id: String,
    id: u64,
}

impl Drop for EphemeralSteerGuard {
    fn drop(&mut self) {
        let Ok(mut map) = EphemeralRuntime::global().active_steers.lock() else {
            return;
        };
        if let Some(entries) = map.get_mut(&self.room_id) {
            entries.retain(|entry| entry.id != self.id);
            if entries.is_empty() {
                map.remove(&self.room_id);
            }
        }
    }
}

pub(super) fn register_ephemeral_steer(
    segment: &RoomSegment,
) -> (EphemeralSteerGuard, mpsc::UnboundedReceiver<String>) {
    let (sender, receiver) = mpsc::unbounded_channel();
    let room_id = &segment.speaker().room_id;
    let id = NEXT_STEER_ID.fetch_add(1, Ordering::Relaxed);
    let mut map = EphemeralRuntime::global()
        .active_steers
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    map.entry(room_id.to_string()).or_default().push(ActiveSteer {
        id,
        target: SteerTarget { segment: segment.clone(), sender },
    });
    (
        EphemeralSteerGuard {
            room_id: room_id.to_string(),
            id,
        },
        receiver,
    )
}

/// Instância rodando na thread. Com `target_agent_id` (menção explícita), só essa instância específica serve.
pub(crate) fn find_steer_target(room_id: &str, target_agent_id: Option<&str>) -> Option<SteerTarget> {
    let map = EphemeralRuntime::global()
        .active_steers
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let entries = map.get(room_id)?;
    let chosen = match target_agent_id {
        Some(target) => entries
            .iter()
            .rev()
            .find(|entry| entry.target.segment.speaker().agent_id.eq_ignore_ascii_case(target))?,
        None => entries.last()?,
    };
    (!chosen.target.sender.is_closed()).then(|| chosen.target.clone())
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
            loads: self.loads.lock().map(|m| m.clone()).unwrap_or_default(),
            in_flight: HashMap::new(),
            interrupted: HashMap::new(),
        };
        let folder = rooms_dir(app);
        let _ = std::fs::create_dir_all(&folder);
        if let Ok(json) = serde_json::to_string_pretty(&payload) {
            // Troca por renomeação: queda no meio da escrita não perde as sessões de todas as threads.
            let staged = folder.join(RUNTIME_STATE_STAGED);
            let saved = std::fs::write(&staged, json).and_then(|()| std::fs::rename(&staged, folder.join(RUNTIME_STATE_FILE)));
            if let Err(error) = saved {
                crate::diagnostics::log_warn!("Não foi possível gravar as sessões das threads: {error}");
            }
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
        if let Ok(mut map) = self.loads.lock() {
            map.extend(parsed.loads);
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

    pub(super) fn load_of(&self, room_id: &str, agent_id: &str) -> SessionLoad {
        let key = session_key(room_id, agent_id);
        self.loads.lock().ok().and_then(|map| map.get(&key).copied()).unwrap_or_default()
    }

    pub(super) fn save_session(&self, app: &AppHandle, room_id: &str, agent_id: &str, session: String, load: SessionLoad) {
        if let Ok(mut map) = self.loads.lock() {
            map.insert(session_key(room_id, agent_id), load);
        }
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
    if let Ok(mut map) = runtime.loads.lock() {
        map.retain(|key, _| !key.starts_with(&prefix));
    }
    {
        let mut locks = runtime.room_locks.lock().unwrap_or_else(|e| e.into_inner());
        locks.retain(|_, lock| Arc::strong_count(lock) > 1);
    }
    {
        let mut stops = runtime.stops.lock().unwrap_or_else(|e| e.into_inner());
        stops.retain(|_, sender| sender.receiver_count() > 0);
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

pub(crate) fn read_interrupted_ephemeral_turn(app: &AppHandle, room_id: &str) -> Option<InFlightEphemeralTurn> {
    with_db(app, |db| db.read_interrupted_ephemeral_run(room_id).ok())
        .flatten()
        .flatten()
}

pub(crate) fn discard_interrupted_ephemeral_turn(app: &AppHandle, room_id: &str) -> bool {
    with_db(app, |db| db.discard_interrupted_ephemeral_run(room_id).ok())
        .flatten()
        .unwrap_or(false)
}

pub(crate) async fn lock_ephemeral_room(room_id: &str) -> OwnedMutexGuard<()> {
    let lock = {
        let mut map = EphemeralRuntime::global()
            .room_locks
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        map.entry(room_id.to_string())
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone()
    };
    lock.lock_owned().await
}

/// Restaura as sessões salvas, importa turnos legados de runtime_state.json e mostra o que os turnos cortados já tinham feito.
pub(crate) async fn restore_ephemeral_runtime(app: AppHandle) {
    EphemeralRuntime::global().load_from_disk(&app);
    if let Some(db) = app.state::<DbState>().db() {
        publish_interrupted_turns(&app, db);
    }
}
