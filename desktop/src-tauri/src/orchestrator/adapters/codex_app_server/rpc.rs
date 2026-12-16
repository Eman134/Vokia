use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use std::time::Duration;

use serde_json::{json, Value as Json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

use crate::claude::ClaudeError;
use crate::mcp::McpSession;
use crate::silent_process::{spawn_silent, SilentChild};
use crate::usage::model::ProviderPlanUsage;

use super::errors::RpcError;
use super::process::{build_app_server_command, terminate_process_tree};
use super::rpc_dispatch::{
    dispatch_incoming_message, fail_all_pending, format_stderr_reason, notify_all_listeners_closed,
};

pub const INITIAL_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(60);
pub const RPC_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
pub(super) const STDERR_TAIL_LINES: usize = 16;

// ==========================================
// 3. Cliente JSON-RPC multiplexado sobre stdio
// ==========================================

#[derive(Debug)]
pub enum ServerEvent {
    Notification(Json),
    ServerRequest {
        id: Json,
        method: String,
        params: Json,
    },
    Closed(String),
}

#[derive(Default)]
pub(super) struct PendingRequests {
    pub(super) map: HashMap<u64, oneshot::Sender<Result<Json, RpcError>>>,
}

#[derive(Default)]
pub(super) struct TurnListeners {
    pub(super) by_thread: HashMap<String, mpsc::UnboundedSender<ServerEvent>>,
}

pub type UsagePushCallback = Arc<dyn Fn(ProviderPlanUsage) + Send + Sync>;

pub struct CodexRpcClient {
    pub(super) writer_tx: mpsc::UnboundedSender<String>,
    pub(super) next_id: AtomicU64,
    pub(super) pending: Arc<StdMutex<PendingRequests>>,
    pub(super) listeners: Arc<StdMutex<TurnListeners>>,
    pub(super) alive: Arc<AtomicBool>,
    pub(super) pid: Option<u32>,
    pub(super) child: Arc<StdMutex<Option<SilentChild>>>,
    pub(super) stderr_tail: Arc<StdMutex<VecDeque<String>>>,
    pub(super) global_usage_push: Arc<StdMutex<Option<UsagePushCallback>>>,
}

impl CodexRpcClient {
    pub fn from_io<R, W>(
        reader: R,
        mut writer: W,
        child: Option<SilentChild>,
        pid: Option<u32>,
        stderr_tail: Arc<StdMutex<VecDeque<String>>>,
    ) -> Arc<Self>
    where
        R: AsyncBufRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let (writer_tx, mut writer_rx) = mpsc::unbounded_channel::<String>();
        let pending = Arc::new(StdMutex::new(PendingRequests::default()));
        let listeners = Arc::new(StdMutex::new(TurnListeners::default()));
        let alive = Arc::new(AtomicBool::new(true));
        let global_usage_push: Arc<StdMutex<Option<UsagePushCallback>>> =
            Arc::new(StdMutex::new(None));

        let alive_writer = Arc::clone(&alive);
        tokio::spawn(async move {
            while let Some(line) = writer_rx.recv().await {
                if writer.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
                if writer.flush().await.is_err() {
                    break;
                }
            }
            alive_writer.store(false, Ordering::SeqCst);
        });

        let pending_reader = Arc::clone(&pending);
        let listeners_reader = Arc::clone(&listeners);
        let alive_reader = Arc::clone(&alive);
        let stderr_reader = Arc::clone(&stderr_tail);
        let usage_push_reader = Arc::clone(&global_usage_push);

        tokio::spawn(async move {
            let mut lines = reader.lines();
            loop {
                match lines.next_line().await {
                    Ok(Some(line)) => {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let Ok(value) = serde_json::from_str::<Json>(trimmed) else {
                            continue;
                        };
                        dispatch_incoming_message(
                            value,
                            &pending_reader,
                            &listeners_reader,
                            &usage_push_reader,
                        );
                    }
                    Ok(None) | Err(_) => break,
                }
            }
            alive_reader.store(false, Ordering::SeqCst);
            let reason = format_stderr_reason(&stderr_reader);
            fail_all_pending(&pending_reader, &reason);
            notify_all_listeners_closed(&listeners_reader, &reason);
        });

        Arc::new(Self {
            writer_tx,
            next_id: AtomicU64::new(1),
            pending,
            listeners,
            alive,
            pid,
            child: Arc::new(StdMutex::new(child)),
            stderr_tail,
            global_usage_push,
        })
    }

    pub fn spawn(
        program: &Path,
        user_args: &[String],
        mcp: Option<&McpSession>,
    ) -> Result<Arc<Self>, ClaudeError> {
        let command = build_app_server_command(program, user_args, mcp);
        let mut child = spawn_silent(command).map_err(ClaudeError::Spawn)?;
        let pid = child.id();
        let stdin = child.stdin.take().ok_or_else(|| {
            if let Some(pid) = pid {
                terminate_process_tree(pid);
            }
            ClaudeError::SessionClosed("codex app-server abriu sem stdin disponível.".to_string())
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            if let Some(pid) = pid {
                terminate_process_tree(pid);
            }
            ClaudeError::SessionClosed("codex app-server abriu sem stdout disponível.".to_string())
        })?;
        let stderr_tail = Arc::new(StdMutex::new(VecDeque::with_capacity(STDERR_TAIL_LINES)));
        if let Some(stderr) = child.stderr.take() {
            let tail_ref = Arc::clone(&stderr_tail);
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let mut guard = tail_ref.lock().unwrap_or_else(PoisonError::into_inner);
                    if guard.len() >= STDERR_TAIL_LINES {
                        guard.pop_front();
                    }
                    guard.push_back(trimmed.to_string());
                }
            });
        }
        Ok(Self::from_io(
            BufReader::new(stdout),
            stdin,
            Some(child),
            pid,
            stderr_tail,
        ))
    }

    pub fn set_global_usage_callback(&self, cb: UsagePushCallback) {
        let mut guard = self
            .global_usage_push
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *guard = Some(cb);
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    pub fn stderr_snapshot(&self) -> String {
        format_stderr_reason(&self.stderr_tail)
    }

    pub fn register_thread_listener(
        &self,
        thread_id: &str,
    ) -> mpsc::UnboundedReceiver<ServerEvent> {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut guard = self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        guard.by_thread.insert(thread_id.to_string(), tx);
        rx
    }

    pub fn unregister_thread_listener(&self, thread_id: &str) {
        let mut guard = self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        guard.by_thread.remove(thread_id);
    }

    pub async fn request(
        &self,
        method: &str,
        params: Json,
        limit: Duration,
    ) -> Result<Json, RpcError> {
        if !self.is_alive() {
            return Err(RpcError {
                code: 0,
                message: self.stderr_snapshot(),
            });
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        {
            let mut guard = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            guard.map.insert(id, tx);
        }
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let mut line = serde_json::to_string(&payload).map_err(|err| RpcError {
            code: 0,
            message: format!("Falha ao serializar requisição JSON-RPC ({method}): {err}"),
        })?;
        line.push('\n');
        if self.writer_tx.send(line).is_err() {
            let mut guard = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            guard.map.remove(&id);
            return Err(RpcError {
                code: 0,
                message: self.stderr_snapshot(),
            });
        }
        match timeout(limit, rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(RpcError {
                code: 0,
                message: self.stderr_snapshot(),
            }),
            Err(_) => {
                let mut guard = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
                guard.map.remove(&id);
                let stderr = self.stderr_snapshot();
                let detail = if stderr.to_ascii_lowercase().contains("backfill") {
                    stderr
                } else {
                    format!(
                        "tempo limite ({}s) aguardando resposta de '{method}'",
                        limit.as_secs()
                    )
                };
                Err(RpcError {
                    code: 0,
                    message: detail,
                })
            }
        }
    }

    pub fn notify(&self, method: &str, params: Json) -> Result<(), RpcError> {
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        let mut line = serde_json::to_string(&payload).map_err(|err| RpcError {
            code: 0,
            message: format!("Falha ao serializar notificação JSON-RPC ({method}): {err}"),
        })?;
        line.push('\n');
        self.writer_tx.send(line).map_err(|_| RpcError {
            code: 0,
            message: self.stderr_snapshot(),
        })
    }

    pub fn respond(&self, id: Json, result: Json) -> Result<(), RpcError> {
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result,
        });
        let mut line = serde_json::to_string(&payload).map_err(|err| RpcError {
            code: 0,
            message: format!("Falha ao serializar resposta JSON-RPC: {err}"),
        })?;
        line.push('\n');
        self.writer_tx.send(line).map_err(|_| RpcError {
            code: 0,
            message: self.stderr_snapshot(),
        })
    }
}
