use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex as StdMutex, PoisonError};

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::ChildStdin;
use tokio::sync::{oneshot, Mutex as AsyncMutex};

use super::config::{StdioMcpServerConfig, STDIO_CALL_TIMEOUT};
use crate::claude::{base_command, kill_process_tree};
use crate::i18n::{self, Locale};

type Reply = Result<Value, String>;
type Pending = Arc<StdMutex<HashMap<String, oneshot::Sender<Reply>>>>;

fn text(locale: Locale, key: &str) -> String {
    i18n::text(locale, &format!("mcpRelay.{key}")).to_string()
}

fn json_id_key(id: &Value) -> Option<String> {
    match id {
        Value::String(s) => Some(format!("s:{s}")),
        Value::Number(n) => Some(format!("n:{n}")),
        _ => None,
    }
}

pub(super) struct StdioMcpProcess {
    stdin: AsyncMutex<ChildStdin>,
    pending: Pending,
    pid: AtomicU32,
    locale: Locale,
}

impl StdioMcpProcess {
    pub(super) fn spawn(cfg: &StdioMcpServerConfig, locale: Locale) -> Result<Arc<Self>, String> {
        let mut cmd = base_command(Path::new(&cfg.command));
        cmd.kill_on_drop(true);
        cmd.args(&cfg.args);
        for (k, v) in &cfg.env {
            cmd.env(k, v);
        }
        if let Some(cwd) = &cfg.cwd {
            cmd.current_dir(cwd);
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(unix)]
        {
            cmd.process_group(0);
        }

        let mut child = cmd.spawn().map_err(|error| {
            i18n::format(
                locale,
                "mcpRelay.spawnFailed",
                &[("name", &cfg.name), ("error", &error.to_string())],
            )
        })?;
        let pid = child.id().unwrap_or(0);
        let missing = |key: &str| i18n::format(locale, key, &[("name", &cfg.name)]);
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| missing("mcpRelay.stdinUnavailable"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| missing("mcpRelay.stdoutUnavailable"))?;

        let pending: Pending = Arc::new(StdMutex::new(HashMap::new()));
        tokio::spawn(read_replies(child, stdout, Arc::clone(&pending), locale));

        Ok(Arc::new(Self {
            stdin: AsyncMutex::new(stdin),
            pending,
            pid: AtomicU32::new(pid),
            locale,
        }))
    }

    fn forget(&self, key: &str) {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
    }

    pub(super) async fn send(&self, payload: &Value) -> Result<Option<Value>, String> {
        let id_key = payload.get("id").and_then(json_id_key);
        let reply = id_key.as_ref().map(|key| {
            let (tx, rx) = oneshot::channel();
            self.pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(key.clone(), tx);
            rx
        });

        let mut line = serde_json::to_string(payload).map_err(|e| e.to_string())?;
        line.push('\n');
        {
            let mut stdin = self.stdin.lock().await;
            if let Err(error) = stdin.write_all(line.as_bytes()).await {
                if let Some(key) = &id_key {
                    self.forget(key);
                }
                return Err(i18n::format(
                    self.locale,
                    "mcpRelay.writeFailed",
                    &[("error", &error.to_string())],
                ));
            }
            let _ = stdin.flush().await;
        }

        let Some(rx) = reply else {
            return Ok(None);
        };
        match tokio::time::timeout(STDIO_CALL_TIMEOUT, rx).await {
            Ok(Ok(Ok(value))) => Ok(Some(value)),
            Ok(Ok(Err(error))) => Err(error),
            Ok(Err(_)) => Err(text(self.locale, "channelClosed")),
            Err(_) => {
                if let Some(key) = &id_key {
                    self.forget(key);
                }
                Err(text(self.locale, "replyTimeout"))
            }
        }
    }

    pub(super) fn terminate(&self) {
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

// Entrega cada resposta ao chamador que a espera; ao fim do stdout, acorda quem ficou pendente com erro.
async fn read_replies(
    mut child: tokio::process::Child,
    stdout: tokio::process::ChildStdout,
    pending: Pending,
    locale: Locale,
) {
    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        let Some(id_key) = value.get("id").and_then(json_id_key) else {
            continue;
        };
        let waiter = pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id_key);
        if let Some(tx) = waiter {
            let _ = tx.send(Ok(value));
        }
    }
    let _ = child.wait().await;
    let mut map = pending.lock().unwrap_or_else(PoisonError::into_inner);
    for (_, tx) in map.drain() {
        let _ = tx.send(Err(text(locale, "exitedUnexpectedly")));
    }
}
