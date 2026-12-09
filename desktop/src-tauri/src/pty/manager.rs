use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use portable_pty::{native_pty_system, Child, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use super::command_builder::{
    build_pty_command, resolve_provider_command, resolve_shell_command, SHELL_PROVIDER_ID,
};
use super::{PTY_EXIT_EVENT, PTY_OUTPUT_EVENT};
use crate::providers::ProviderRegistry;

const DEFAULT_COLS: u16 = 120;
const DEFAULT_ROWS: u16 = 32;
const READ_CHUNK_SIZE: usize = 8192;
const MAX_REPLAY_BYTES: usize = 65_536;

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
    pub command: String,
    pub title: String,
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
    pub pid: Option<u32>,
    pub alive: bool,
    pub exit_code: Option<u32>,
    pub created_at: u64,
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

struct PtySession {
    info: PtySessionInfo,
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
    alive: Arc<AtomicBool>,
    exit_code: Arc<Mutex<Option<u32>>>,
    replay: Arc<Mutex<VecDeque<u8>>>,
}

impl PtySession {
    fn snapshot(&self, include_replay: bool) -> PtySessionInfo {
        let mut info = self.info.clone();
        info.alive = self.alive.load(Ordering::SeqCst);
        info.exit_code = *self
            .exit_code
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if include_replay {
            let guard = self.replay.lock().unwrap_or_else(PoisonError::into_inner);
            if !guard.is_empty() {
                let bytes: Vec<u8> = guard.iter().copied().collect();
                info.replay_base64 = Some(BASE64.encode(bytes));
            }
        }
        info
    }
}

pub struct PtyManager {
    sessions: Mutex<HashMap<String, Arc<PtySession>>>,
    next_id: AtomicU64,
}

impl Default for PtyManager {
    fn default() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        }
    }
}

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
            return Err("Provedor não informado para abrir terminal.".to_string());
        }

        let resolved = if provider_id.eq_ignore_ascii_case(SHELL_PROVIDER_ID) {
            resolve_shell_command()
        } else {
            let config = providers
                .get(&provider_id)
                .map_err(|e| format!("Provedor inválido ({provider_id}): {e}"))?;
            resolve_provider_command(
                &config,
                req.model.as_deref(),
                req.effort.as_deref(),
                initial_context,
            )
        };

        let cols = req.cols.unwrap_or(DEFAULT_COLS).clamp(20, 400);
        let rows = req.rows.unwrap_or(DEFAULT_ROWS).clamp(5, 200);
        let cwd_path = req
            .cwd
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let cwd_display = cwd_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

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

        let id = format!("pty-{}", self.next_id.fetch_add(1, Ordering::SeqCst));
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let title = req
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| resolved.display_command.clone());

        let info = PtySessionInfo {
            id: id.clone(),
            provider_id,
            provider_label: resolved.provider_label,
            model: resolved.model_label,
            command: resolved.display_command,
            title,
            cwd: cwd_display,
            cols,
            rows,
            pid,
            alive: true,
            exit_code: None,
            created_at: now_ms,
            replay_base64: None,
        };

        let alive = Arc::new(AtomicBool::new(true));
        let exit_code = Arc::new(Mutex::new(None));
        let replay = Arc::new(Mutex::new(VecDeque::with_capacity(4096)));
        let child_arc = Arc::new(Mutex::new(child));

        let session = Arc::new(PtySession {
            info: info.clone(),
            master: Mutex::new(pair.master),
            writer: Mutex::new(writer),
            child: Arc::clone(&child_arc),
            alive: Arc::clone(&alive),
            exit_code: Arc::clone(&exit_code),
            replay: Arc::clone(&replay),
        });

        {
            let mut map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            map.insert(id.clone(), session);
        }

        let app_handle = app.clone();
        let session_id = id.clone();
        std::thread::Builder::new()
            .name(format!("vokia-pty-{session_id}"))
            .spawn(move || {
                let mut buf = [0u8; READ_CHUNK_SIZE];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            let chunk = &buf[..n];
                            {
                                let mut ring = replay.lock().unwrap_or_else(PoisonError::into_inner);
                                for &b in chunk {
                                    if ring.len() >= MAX_REPLAY_BYTES {
                                        ring.pop_front();
                                    }
                                    ring.push_back(b);
                                }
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

                let code = child_arc
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .wait()
                    .ok()
                    .map(|status| status.exit_code());
                *exit_code.lock().unwrap_or_else(PoisonError::into_inner) = code;
                alive.store(false, Ordering::SeqCst);

                let _ = app_handle.emit(
                    PTY_EXIT_EVENT,
                    PtyExitEvent {
                        id: session_id,
                        exit_code: code,
                    },
                );
            })
            .map_err(|e| format!("Falha ao iniciar leitor do PTY: {e}"))?;

        Ok(info)
    }

    pub fn write(&self, id: &str, data: &str) -> Result<(), String> {
        let session = self.get(id)?;
        let mut writer = session
            .writer
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        writer
            .write_all(data.as_bytes())
            .and_then(|_| writer.flush())
            .map_err(|e| format!("Falha ao escrever no terminal {id}: {e}"))
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let session = self.get(id)?;
        let master = session
            .master
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        master
            .resize(PtySize {
                rows: rows.clamp(5, 200),
                cols: cols.clamp(20, 400),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Falha ao redimensionar terminal {id}: {e}"))
    }

    pub fn kill(&self, id: &str) -> Result<(), String> {
        let session = {
            let mut map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            map.remove(id)
        };
        let Some(session) = session else {
            return Err(format!("Terminal não encontrado: {id}"));
        };
        session.alive.store(false, Ordering::SeqCst);
        std::thread::spawn(move || {
            let _ = session
                .child
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .kill();
            drop(session);
        });
        Ok(())
    }

    pub fn list(&self, include_replay: bool) -> Vec<PtySessionInfo> {
        let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        let mut list: Vec<PtySessionInfo> = map
            .values()
            .map(|session| session.snapshot(include_replay))
            .collect();
        list.sort_by_key(|item| item.created_at);
        list
    }

    pub fn kill_all(&self) {
        let sessions: Vec<Arc<PtySession>> = {
            let mut map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
            map.drain().map(|(_, v)| v).collect()
        };
        for session in sessions {
            session.alive.store(false, Ordering::SeqCst);
            let _ = session
                .child
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .kill();
        }
    }

    fn get(&self, id: &str) -> Result<Arc<PtySession>, String> {
        let map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        map.get(id)
            .cloned()
            .ok_or_else(|| format!("Terminal não encontrado: {id}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pty::command_builder::{build_pty_command, ResolvedPtyCommand};
    use std::collections::BTreeMap;

    #[test]
    fn pty_manager_starts_empty_and_rejects_unknown_session() {
        let manager = PtyManager::default();
        assert!(manager.list(false).is_empty());
        assert!(manager.write("pty-999", "hi").is_err());
        assert!(manager.resize("pty-999", 80, 24).is_err());
        assert!(manager.kill("pty-999").is_err());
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
        };

        #[cfg(not(windows))]
        let resolved = ResolvedPtyCommand {
            program: "/bin/sh".to_string(),
            args: Vec::new(),
            display_command: "sh".to_string(),
            provider_label: "sh".to_string(),
            model_label: "sh".to_string(),
            env: BTreeMap::new(),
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
}
