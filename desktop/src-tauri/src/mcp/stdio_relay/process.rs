use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, PoisonError};

use serde_json::{json, Value};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::{oneshot, Mutex as AsyncMutex};

use super::config::{StdioMcpServerConfig, STDIO_CALL_TIMEOUT};
use crate::claude::{base_command, kill_process_tree};
use crate::i18n::{self, Locale};
use crate::line_reader::LossyLines;

pub(super) const INITIALIZE: &str = "initialize";
pub(super) const INITIALIZED: &str = "notifications/initialized";
const CANCELLED: &str = "notifications/cancelled";
const PING: &str = "ping";
const METHOD_NOT_FOUND: i64 = -32601;

type Reply = Result<Value, String>;
struct Waiter {
    session: String,
    client_id: Value,
    reply: oneshot::Sender<Reply>,
}

type Pending = Arc<StdMutex<HashMap<u64, Waiter>>>;

fn text(locale: Locale, key: &str) -> String {
    i18n::text(locale, &format!("mcpRelay.{key}")).to_string()
}

pub(super) struct StdioMcpProcess {
    config: StdioMcpServerConfig,
    stdin: Arc<AsyncMutex<ChildStdin>>,
    pending: Pending,
    next_id: AtomicU64,
    // Resposta do `initialize`: o processo é um só, então só o primeiro cliente faz a apresentação de verdade.
    handshake: AsyncMutex<Option<Value>>,
    alive: Arc<AtomicBool>,
    pid: AtomicU32,
    locale: Locale,
}

impl StdioMcpProcess {
    pub(super) fn spawn(cfg: &StdioMcpServerConfig, locale: Locale) -> Result<Arc<Self>, String> {
        let mut child = command_of(cfg).spawn().map_err(|error| {
            i18n::format(
                locale,
                "mcpRelay.spawnFailed",
                &[("name", &cfg.name), ("error", &error.to_string())],
            )
        })?;
        let pid = child.id().unwrap_or(0);
        let missing = |key: &str| i18n::format(locale, key, &[("name", &cfg.name)]);
        let stdin = child.stdin.take().ok_or_else(|| missing("mcpRelay.stdinUnavailable"))?;
        let stdout = child.stdout.take().ok_or_else(|| missing("mcpRelay.stdoutUnavailable"))?;

        let process = Arc::new(Self {
            config: cfg.clone(),
            stdin: Arc::new(AsyncMutex::new(stdin)),
            pending: Pending::default(),
            next_id: AtomicU64::new(1),
            handshake: AsyncMutex::new(None),
            alive: Arc::new(AtomicBool::new(true)),
            pid: AtomicU32::new(pid),
            locale,
        });
        let reader = ReplyReader {
            stdin: Arc::clone(&process.stdin),
            pending: Arc::clone(&process.pending),
            alive: Arc::clone(&process.alive),
            locale,
        };
        tokio::spawn(reader.run(child, stdout));
        Ok(process)
    }

    pub(super) fn serves(&self, cfg: &StdioMcpServerConfig) -> bool {
        self.alive.load(Ordering::SeqCst) && self.config == *cfg
    }

    // Devolve a resposta JSON-RPC completa do servidor, com `result` ou `error`.
    pub(super) async fn initialize(&self, session: &str, params: &Value) -> Reply {
        let mut handshake = self.handshake.lock().await;
        if let Some(known) = handshake.as_ref() {
            return Ok(known.clone());
        }
        let payload = json!({ "jsonrpc": "2.0", "id": 0, "method": INITIALIZE, "params": params });
        let reply = self.request(session, &payload).await?;
        if reply.get("result").is_some() {
            self.write(&json!({ "jsonrpc": "2.0", "method": INITIALIZED })).await?;
            *handshake = Some(reply.clone());
        }
        Ok(reply)
    }

    pub(super) async fn send(&self, session: &str, payload: &Value) -> Result<Option<Value>, String> {
        if payload.get("id").is_some_and(|id| !id.is_null()) {
            return self.request(session, payload).await.map(Some);
        }
        if payload.get("method").and_then(Value::as_str) == Some(CANCELLED) {
            if let Some(translated) = self.translated_cancel(session, payload) {
                self.write(&translated).await?;
            }
            return Ok(None);
        }
        self.write(payload).await.map(|()| None)
    }

    // Várias sessões dividem o processo e todas contam os ids a partir de 1: cada pedido viaja com um id do relay.
    async fn request(&self, session: &str, payload: &Value) -> Reply {
        let client_id = payload.get("id").cloned().unwrap_or(Value::Null);
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        let waiter = Waiter { session: session.to_string(), client_id: client_id.clone(), reply: tx };
        self.pending.lock().unwrap_or_else(PoisonError::into_inner).insert(id, waiter);
        let _cleanup = ForgetOnDrop { pending: &self.pending, id };
        if !self.alive.load(Ordering::SeqCst) {
            return Err(text(self.locale, "exitedUnexpectedly"));
        }

        let mut outgoing = payload.clone();
        outgoing["id"] = json!(id);
        self.write(&outgoing).await?;
        let mut reply = match tokio::time::timeout(STDIO_CALL_TIMEOUT, rx).await {
            Ok(Ok(reply)) => reply?,
            Ok(Err(_)) => return Err(text(self.locale, "channelClosed")),
            Err(_) => return Err(text(self.locale, "replyTimeout")),
        };
        reply["id"] = client_id;
        Ok(reply)
    }

    fn translated_cancel(&self, session: &str, payload: &Value) -> Option<Value> {
        let cancelled = payload.pointer("/params/requestId")?;
        let pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let (id, _) = pending
            .iter()
            .find(|(_, waiter)| waiter.session == session && waiter.client_id == *cancelled)?;
        let mut translated = payload.clone();
        translated["params"]["requestId"] = json!(id);
        Some(translated)
    }

    async fn write(&self, payload: &Value) -> Result<(), String> {
        write_line(&self.stdin, payload)
            .await
            .map_err(|error| i18n::format(self.locale, "mcpRelay.writeFailed", &[("error", &error.to_string())]))
    }

    pub(super) fn terminate(&self) {
        self.alive.store(false, Ordering::SeqCst);
        let pid = self.pid.swap(0, Ordering::SeqCst);
        if pid == 0 {
            return;
        }
        #[cfg(not(windows))]
        {
            let pgid = format!("-{pid}");
            let _ = std::process::Command::new("kill")
                .args(["-TERM", &pgid])
                .output();
        }
        kill_process_tree(pid);
    }
}

impl Drop for StdioMcpProcess {
    fn drop(&mut self) {
        self.terminate();
    }
}

struct ForgetOnDrop<'a> {
    pending: &'a Pending,
    id: u64,
}

impl Drop for ForgetOnDrop<'_> {
    fn drop(&mut self) {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.id);
    }
}

fn command_of(cfg: &StdioMcpServerConfig) -> tokio::process::Command {
    let mut command = base_command(Path::new(&cfg.command));
    command
        .kill_on_drop(true)
        .args(&cfg.args)
        .envs(&cfg.env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(cwd) = &cfg.cwd {
        command.current_dir(cwd);
    }
    #[cfg(unix)]
    command.process_group(0);
    command
}

async fn write_line(stdin: &AsyncMutex<ChildStdin>, payload: &Value) -> std::io::Result<()> {
    let mut stdin = stdin.lock().await;
    stdin.write_all(format!("{payload}\n").as_bytes()).await?;
    stdin.flush().await
}

struct ReplyReader {
    stdin: Arc<AsyncMutex<ChildStdin>>,
    pending: Pending,
    alive: Arc<AtomicBool>,
    locale: Locale,
}

impl ReplyReader {
    // Entrega cada resposta ao chamador que a espera; ao fim do stdout, acorda quem ficou pendente com erro.
    async fn run(self, mut child: Child, stdout: ChildStdout) {
        let mut lines = LossyLines::new(BufReader::new(stdout));
        while let Ok(Some(line)) = lines.next_line().await {
            let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
                continue;
            };
            if value.get("method").is_some() {
                self.answer_server_request(&value).await;
                continue;
            }
            let Some(id) = value.get("id").and_then(Value::as_u64) else {
                continue;
            };
            let waiter = self.pending.lock().unwrap_or_else(PoisonError::into_inner).remove(&id);
            if let Some(waiter) = waiter {
                let _ = waiter.reply.send(Ok(value));
            }
        }
        // Antes de acordar os pendentes: quem tentar de novo já precisa encontrar o processo como encerrado.
        self.alive.store(false, Ordering::SeqCst);
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner).drain().collect::<Vec<_>>();
        for (_, waiter) in pending.drain(..) {
            let _ = waiter.reply.send(Err(text(self.locale, "exitedUnexpectedly")));
        }
        let _ = child.wait().await;
    }

    // O relay não anuncia capacidades de cliente; sem resposta, um servidor que pergunte mesmo assim ficaria parado.
    async fn answer_server_request(&self, request: &Value) {
        let Some(id) = request.get("id").filter(|id| !id.is_null()) else {
            return;
        };
        let answer = if request["method"] == PING {
            json!({ "jsonrpc": "2.0", "id": id, "result": {} })
        } else {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": METHOD_NOT_FOUND, "message": text(self.locale, "clientRequestUnsupported") },
            })
        };
        let _ = write_line(&self.stdin, &answer).await;
    }
}
