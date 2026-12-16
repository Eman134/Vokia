use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{json, Value as Json};
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::{mpsc, Notify};

use crate::claude::kill_process_tree;

const DEFAULT_OUTPUT_BYTE_LIMIT: usize = 64 * 1024;
const LIVE_OUTPUT_TAIL_CHARS: usize = 2000;
const LIVE_EMIT_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Debug)]
pub struct TerminalOutputUpdate {
    pub terminal_id: String,
    pub command_label: String,
    pub tail_output: String,
    pub exit_code: Option<i32>,
}

#[derive(Clone, Debug)]
struct ExitStatusInfo {
    exit_code: Option<i32>,
    signal: Option<String>,
}

impl ExitStatusInfo {
    fn to_json(&self) -> Json {
        json!({
            "exitCode": self.exit_code,
            "signal": self.signal,
        })
    }
}

pub struct TerminalBuffer {
    output: String,
    truncated: bool,
    byte_limit: usize,
    exit_status: Option<ExitStatusInfo>,
    last_emit: Option<Instant>,
}

impl TerminalBuffer {
    fn new(byte_limit: usize) -> Self {
        Self {
            output: String::new(),
            truncated: false,
            byte_limit: byte_limit.max(1024),
            exit_status: None,
            last_emit: None,
        }
    }

    fn append_bytes(&mut self, bytes: &[u8]) {
        let chunk = String::from_utf8_lossy(bytes);
        if chunk.is_empty() {
            return;
        }
        self.output.push_str(&chunk);
        if self.output.len() > self.byte_limit {
            self.truncated = true;
            let excess = self.output.len() - self.byte_limit;
            let mut cut = excess;
            while cut < self.output.len() && !self.output.is_char_boundary(cut) {
                cut += 1;
            }
            self.output.drain(..cut);
        }
    }

    fn tail_for_ui(&self) -> String {
        tail_chars(self.output.trim(), LIVE_OUTPUT_TAIL_CHARS)
    }
}

struct TerminalEntry {
    pid: Option<u32>,
    buffer: Arc<StdMutex<TerminalBuffer>>,
    exit_notify: Arc<Notify>,
}

pub struct AcpTerminalManager {
    default_cwd: PathBuf,
    next_id: AtomicU64,
    terminals: HashMap<String, TerminalEntry>,
    update_tx: mpsc::UnboundedSender<TerminalOutputUpdate>,
}

impl AcpTerminalManager {
    pub fn new(
        default_cwd: PathBuf,
        update_tx: mpsc::UnboundedSender<TerminalOutputUpdate>,
    ) -> Self {
        Self {
            default_cwd,
            next_id: AtomicU64::new(1),
            terminals: HashMap::new(),
            update_tx,
        }
    }

    pub fn create(&mut self, params: &Json) -> Result<Json, (i64, String)> {
        let command = params
            .get("command")
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                (
                    -32602,
                    "parâmetro 'command' ausente em terminal/create".to_string(),
                )
            })?;

        let args: Vec<String> = params
            .get("args")
            .and_then(Json::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        let cwd = params
            .get("cwd")
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.default_cwd.clone());

        let byte_limit = params
            .get("outputByteLimit")
            .and_then(Json::as_u64)
            .map(|v| v as usize)
            .unwrap_or(DEFAULT_OUTPUT_BYTE_LIMIT);

        let mut cmd = build_command(command, &args, &cwd);
        apply_env(&mut cmd, params.get("env"));
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            cmd.creation_flags(crate::silent_process::CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| {
            (
                -32000,
                format!("falha ao iniciar terminal '{command}': {e}"),
            )
        })?;

        let pid = child.id();
        let terminal_id = format!("term-{}", self.next_id.fetch_add(1, Ordering::Relaxed));
        let command_label = if args.is_empty() {
            command.to_string()
        } else {
            format!("{command} {}", args.join(" "))
        };

        let buffer = Arc::new(StdMutex::new(TerminalBuffer::new(byte_limit)));
        let exit_notify = Arc::new(Notify::new());

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        if let Some(out) = stdout {
            spawn_stream_reader(
                out,
                terminal_id.clone(),
                command_label.clone(),
                Arc::clone(&buffer),
                self.update_tx.clone(),
            );
        }
        if let Some(err) = stderr {
            spawn_stream_reader(
                err,
                terminal_id.clone(),
                command_label.clone(),
                Arc::clone(&buffer),
                self.update_tx.clone(),
            );
        }

        let wait_buf = Arc::clone(&buffer);
        let wait_notify = Arc::clone(&exit_notify);
        let wait_tx = self.update_tx.clone();
        let wait_id = terminal_id.clone();
        let wait_label = command_label.clone();

        tokio::spawn(async move {
            let status = child.wait().await;
            let info = match status {
                Ok(s) => ExitStatusInfo {
                    exit_code: s.code(),
                    signal: None,
                },
                Err(_) => ExitStatusInfo {
                    exit_code: None,
                    signal: None,
                },
            };
            let tail = {
                let mut guard = wait_buf.lock().unwrap_or_else(PoisonError::into_inner);
                guard.exit_status = Some(info.clone());
                guard.tail_for_ui()
            };
            let _ = wait_tx.send(TerminalOutputUpdate {
                terminal_id: wait_id,
                command_label: wait_label,
                tail_output: tail,
                exit_code: info.exit_code,
            });
            wait_notify.notify_waiters();
        });

        self.terminals.insert(
            terminal_id.clone(),
            TerminalEntry {
                pid,
                buffer,
                exit_notify,
            },
        );

        Ok(json!({ "terminalId": terminal_id }))
    }

    pub fn output(&self, params: &Json) -> Result<Json, (i64, String)> {
        let terminal_id = extract_terminal_id(params)?;
        let entry = self
            .terminals
            .get(terminal_id)
            .ok_or_else(|| (-32001, format!("terminal desconhecido: {terminal_id}")))?;

        let guard = entry.buffer.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(json!({
            "output": guard.output,
            "truncated": guard.truncated,
            "exitStatus": guard.exit_status.as_ref().map(ExitStatusInfo::to_json),
        }))
    }

    pub fn wait_target(
        &self,
        params: &Json,
    ) -> Result<(Arc<StdMutex<TerminalBuffer>>, Arc<Notify>), (i64, String)> {
        let terminal_id = extract_terminal_id(params)?;
        let entry = self
            .terminals
            .get(terminal_id)
            .ok_or_else(|| (-32001, format!("terminal desconhecido: {terminal_id}")))?;
        Ok((Arc::clone(&entry.buffer), Arc::clone(&entry.exit_notify)))
    }

    pub fn kill(&mut self, params: &Json) -> Result<Json, (i64, String)> {
        let terminal_id = extract_terminal_id(params)?;
        let entry = self
            .terminals
            .get(terminal_id)
            .ok_or_else(|| (-32001, format!("terminal desconhecido: {terminal_id}")))?;
        let still_running = entry
            .buffer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .exit_status
            .is_none();
        if still_running {
            if let Some(pid) = entry.pid {
                kill_process_tree(pid);
            }
        }
        Ok(json!({}))
    }

    pub fn release(&mut self, params: &Json) -> Result<Json, (i64, String)> {
        let terminal_id = extract_terminal_id(params)?;
        if let Some(entry) = self.terminals.remove(terminal_id) {
            let still_running = entry
                .buffer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .exit_status
                .is_none();
            if still_running {
                if let Some(pid) = entry.pid {
                    kill_process_tree(pid);
                }
            }
        }
        Ok(json!({}))
    }
}

impl Drop for AcpTerminalManager {
    fn drop(&mut self) {
        for (_, entry) in self.terminals.drain() {
            let still_running = entry
                .buffer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .exit_status
                .is_none();
            if still_running {
                if let Some(pid) = entry.pid {
                    kill_process_tree(pid);
                }
            }
        }
    }
}

pub async fn wait_for_terminal_exit(
    buffer: Arc<StdMutex<TerminalBuffer>>,
    notify: Arc<Notify>,
) -> Json {
    loop {
        let notified = notify.notified();
        {
            let guard = buffer.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(info) = &guard.exit_status {
                return info.to_json();
            }
        }
        notified.await;
    }
}

fn extract_terminal_id(params: &Json) -> Result<&str, (i64, String)> {
    params
        .get("terminalId")
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| (-32602, "parâmetro 'terminalId' ausente".to_string()))
}

fn build_command(command: &str, args: &[String], cwd: &Path) -> Command {
    let mut cmd = if !args.is_empty() {
        let mut c = Command::new(command);
        c.args(args);
        c
    } else if command.contains(char::is_whitespace) {
        #[cfg(windows)]
        {
            let mut c = Command::new("cmd");
            c.args(["/C", command]);
            c
        }
        #[cfg(not(windows))]
        {
            let mut c = Command::new("sh");
            c.args(["-c", command]);
            c
        }
    } else {
        Command::new(command)
    };
    if cwd.is_dir() {
        cmd.current_dir(cwd);
    }
    cmd
}

fn apply_env(cmd: &mut Command, env: Option<&Json>) {
    let Some(val) = env else {
        return;
    };
    if let Some(arr) = val.as_array() {
        for item in arr {
            if let (Some(name), Some(value)) = (
                item.get("name").and_then(Json::as_str),
                item.get("value").and_then(Json::as_str),
            ) {
                cmd.env(name, value);
            }
        }
    } else if let Some(obj) = val.as_object() {
        for (name, value) in obj {
            if let Some(v) = value.as_str() {
                cmd.env(name, v);
            }
        }
    }
}

fn spawn_stream_reader<R>(
    mut reader: R,
    terminal_id: String,
    command_label: String,
    buffer: Arc<StdMutex<TerminalBuffer>>,
    update_tx: mpsc::UnboundedSender<TerminalOutputUpdate>,
) where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut chunk = [0u8; 4096];
        loop {
            match reader.read(&mut chunk).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let maybe_tail = {
                        let mut guard = buffer.lock().unwrap_or_else(PoisonError::into_inner);
                        guard.append_bytes(&chunk[..n]);
                        let should_emit = guard
                            .last_emit
                            .is_none_or(|t| t.elapsed() >= LIVE_EMIT_INTERVAL);
                        if should_emit {
                            guard.last_emit = Some(Instant::now());
                            let tail = guard.tail_for_ui();
                            (!tail.is_empty()).then_some(tail)
                        } else {
                            None
                        }
                    };
                    if let Some(tail) = maybe_tail {
                        let _ = update_tx.send(TerminalOutputUpdate {
                            terminal_id: terminal_id.clone(),
                            command_label: command_label.clone(),
                            tail_output: tail,
                            exit_code: None,
                        });
                    }
                }
            }
        }
    });
}

fn tail_chars(text: &str, max_chars: usize) -> String {
    let total = text.chars().count();
    if total <= max_chars {
        return text.to_string();
    }
    let skip = total - max_chars;
    text.chars().skip(skip).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn acp_terminal_create_output_wait_and_release() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut mgr = AcpTerminalManager::new(cwd, tx);

        #[cfg(windows)]
        let params = json!({ "command": "cmd", "args": ["/C", "echo hello-acp-terminal"] });
        #[cfg(not(windows))]
        let params = json!({ "command": "sh", "args": ["-c", "echo hello-acp-terminal"] });

        let created = mgr.create(&params).expect("terminal/create deve funcionar");
        let term_id = created["terminalId"]
            .as_str()
            .expect("terminalId")
            .to_string();

        let (buf, notify) = mgr
            .wait_target(&json!({ "terminalId": term_id }))
            .expect("wait_target");
        let exit = wait_for_terminal_exit(buf, notify).await;
        assert_eq!(exit["exitCode"].as_i64(), Some(0));

        let out = mgr
            .output(&json!({ "terminalId": term_id }))
            .expect("output");
        assert!(out["output"]
            .as_str()
            .unwrap_or("")
            .contains("hello-acp-terminal"));

        // Deve ter emitido ao menos uma atualização para o canal de live output.
        let mut saw_output = false;
        while let Ok(upd) = rx.try_recv() {
            if upd.terminal_id == term_id && upd.tail_output.contains("hello-acp-terminal") {
                saw_output = true;
            }
        }
        assert!(saw_output);

        mgr.release(&json!({ "terminalId": term_id }))
            .expect("release");
        assert!(mgr.output(&json!({ "terminalId": term_id })).is_err());
    }
}
