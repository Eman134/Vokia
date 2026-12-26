use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::db::Db;

const AWAKE_CONFIG_SETTING_KEY: &str = "awake_config";
/// Mesmos atalhos oferecidos pela barra superior (`useAwake.ts`).
pub(crate) const AWAKE_PRESET_MINUTES: [u32; 4] = [15, 30, 60, 120];

/// Modo escolhido pelo usuário, gravado pelo frontend; um timer vencido conta como desligado.
#[derive(Debug, PartialEq)]
pub(crate) struct AwakeConfig {
    pub mode: String,
    pub timed_minutes: Option<u32>,
}

impl Default for AwakeConfig {
    fn default() -> Self {
        Self { mode: "off".to_string(), timed_minutes: None }
    }
}

impl AwakeConfig {
    pub(crate) fn load(db: &Db) -> Self {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as f64)
            .unwrap_or(0.0);
        db.load_settings()
            .ok()
            .and_then(|settings| settings.get(AWAKE_CONFIG_SETTING_KEY).map(|raw| Self::parse(raw, now_ms)))
            .unwrap_or_default()
    }

    fn parse(raw: &str, now_ms: f64) -> Self {
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(raw) else {
            return Self::default();
        };
        let mode = parsed.get("mode").and_then(|value| value.as_str()).unwrap_or("off");
        let expired = mode == "timed"
            && parsed.get("expiresAt").and_then(|value| value.as_f64()).is_none_or(|at| at <= now_ms);
        if expired {
            return Self::default();
        }
        Self {
            mode: mode.to_string(),
            timed_minutes: parsed
                .get("timedMinutes")
                .and_then(|value| value.as_u64())
                .and_then(|minutes| u32::try_from(minutes).ok()),
        }
    }
}

#[derive(Default)]
pub struct AwakeManager {
    inner: Mutex<Option<AwakeGuard>>,
}

impl AwakeManager {
    pub fn set_active(&self, active: bool) -> Result<(), String> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if active {
            if guard.is_none() {
                *guard = Some(AwakeGuard::acquire()?);
            }
        } else {
            *guard = None;
        }
        Ok(())
    }

    pub fn is_active(&self) -> bool {
        self.inner
            .lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }
}

struct AwakeGuard {
    #[cfg(target_os = "windows")]
    stop_tx: Option<std::sync::mpsc::Sender<()>>,
    #[cfg(target_os = "windows")]
    thread: Option<std::thread::JoinHandle<()>>,
    #[cfg(not(target_os = "windows"))]
    child: std::process::Child,
}

impl AwakeGuard {
    #[cfg(target_os = "windows")]
    fn acquire() -> Result<Self, String> {
        use std::sync::mpsc;
        use windows_sys::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
        };

        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();

        let thread = std::thread::Builder::new()
            .name("vokia-awake".into())
            .spawn(move || {
                let prev = unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
                if prev == 0 {
                    let _ = ready_tx.send(Err("SetThreadExecutionState failed".into()));
                    return;
                }
                let _ = ready_tx.send(Ok(()));
                let _ = stop_rx.recv();
                unsafe {
                    SetThreadExecutionState(ES_CONTINUOUS);
                }
            })
            .map_err(|e| format!("failed to start awake thread: {e}"))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop_tx: Some(stop_tx),
                thread: Some(thread),
            }),
            Ok(Err(err)) => {
                let _ = thread.join();
                Err(err)
            }
            Err(err) => {
                let _ = thread.join();
                Err(format!("awake thread aborted: {err}"))
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn acquire() -> Result<Self, String> {
        use std::process::{Command, Stdio};
        let child = Command::new("/usr/bin/caffeinate")
            .args(["-i", "-s"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to spawn caffeinate: {e}"))?;
        Ok(Self { child })
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    fn acquire() -> Result<Self, String> {
        use std::process::{Command, Stdio};
        let child = Command::new("systemd-inhibit")
            .args([
                "--what=idle",
                "--who=Vokia",
                "--why=Vokia Awake",
                "--mode=block",
                "sleep",
                "infinity",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to spawn systemd-inhibit: {e}"))?;
        Ok(Self { child })
    }
}

impl Drop for AwakeGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        {
            if let Some(tx) = self.stop_tx.take() {
                let _ = tx.send(());
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
