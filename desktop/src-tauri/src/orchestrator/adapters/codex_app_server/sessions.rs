use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::Mutex as AsyncMutex;

use crate::claude::ClaudeError;
use crate::orchestrator::session_pool::NO_PID;
use crate::session_key::SessionKey;
use crate::usage::model::ProviderPlanUsage;

use super::collector::CumulativeTokenCheckpoint;
use super::process::{CodexIdleConfig, ServerKey};
use super::rpc::{CodexRpcClient, UsagePushCallback};

pub const THREAD_IDLE_UNSUBSCRIBE_TIMEOUT: Duration = Duration::from_secs(5 * 60);
pub const SERVER_IDLE_SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerLifecycleState {
    Stopped,
    Starting,
    Ready,
    Idle,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadLifecycleState {
    New,
    Active,
    Idle,
    Unloaded,
    Resumed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReapReport {
    pub unsubscribed_threads: Vec<String>,
    pub closed_servers: usize,
}

// ==========================================
// 5. Pool de sessões ociosas (CodexIdleSessions)
// ==========================================

#[derive(Clone)]
pub struct CodexThreadEntry {
    pub key: SessionKey,
    pub server_key: ServerKey,
    pub thread_id: String,
    pub state: ThreadLifecycleState,
    pub item_id: Option<String>,
    pub cwd: Option<PathBuf>,
    pub model: String,
    pub active_turn_id: Option<String>,
    pub pending_approvals: u32,
    pub open_questions: u32,
    pub background_terminals: u32,
    pub last_used: Instant,
    pub cumulative_usage: CumulativeTokenCheckpoint,
}

impl CodexThreadEntry {
    pub fn is_protected_from_unload(&self) -> bool {
        self.active_turn_id.is_some()
            || self.pending_approvals > 0
            || self.open_questions > 0
            || self.background_terminals > 0
    }

    pub fn can_unsubscribe(&self, now: Instant, idle_limit: Duration, external_busy: bool) -> bool {
        if self.state == ThreadLifecycleState::Unloaded
            || self.is_protected_from_unload()
            || external_busy
        {
            return false;
        }
        now.saturating_duration_since(self.last_used) >= idle_limit
    }
}

pub(super) struct ServerEntry {
    pub(super) state: ServerLifecycleState,
    pub(super) client: Option<Arc<CodexRpcClient>>,
    pub(super) last_used: Instant,
}

pub struct CodexIdleSessions {
    pub(super) config: CodexIdleConfig,
    pub(super) servers: AsyncMutex<HashMap<ServerKey, ServerEntry>>,
    pub(super) threads: StdMutex<HashMap<SessionKey, CodexThreadEntry>>,
    pub(super) active_pids: StdMutex<Vec<u32>>,
    // O Codex informa o uso acumulado da thread: o turno retomado desconta o que já foi contado.
    pub(super) kept_usage: StdMutex<HashMap<String, CumulativeTokenCheckpoint>>,
}

impl Default for CodexIdleSessions {
    fn default() -> Self {
        Self::with_config(CodexIdleConfig::default())
    }
}

impl CodexIdleSessions {
    pub fn with_config(config: CodexIdleConfig) -> Self {
        Self {
            config,
            servers: AsyncMutex::new(HashMap::new()),
            threads: StdMutex::new(HashMap::new()),
            active_pids: StdMutex::new(Vec::new()),
            kept_usage: StdMutex::default(),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub async fn register_client_for_test(
        &self,
        key: ServerKey,
        client: Arc<CodexRpcClient>,
        now: Instant,
    ) {
        if let Some(pid) = client.pid() {
            self.track_pid(pid);
        }
        let mut servers = self.servers.lock().await;
        servers.insert(
            key,
            ServerEntry {
                state: ServerLifecycleState::Ready,
                client: Some(client),
                last_used: now,
            },
        );
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub async fn server_state(&self, key: &ServerKey) -> ServerLifecycleState {
        let servers = self.servers.lock().await;
        servers
            .get(key)
            .map(|entry| entry.state)
            .unwrap_or(ServerLifecycleState::Stopped)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn thread_snapshot(&self, key: &SessionKey) -> Option<CodexThreadEntry> {
        self.threads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .cloned()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn set_thread_guards_for_test(
        &self,
        key: &SessionKey,
        pending_approvals: u32,
        open_questions: u32,
        background_terminals: u32,
    ) {
        let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = threads.get_mut(key) {
            entry.pending_approvals = pending_approvals;
            entry.open_questions = open_questions;
            entry.background_terminals = background_terminals;
        }
    }

    pub(super) fn track_pid(&self, pid: u32) {
        if pid == NO_PID {
            return;
        }
        let mut pids = self
            .active_pids
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !pids.contains(&pid) {
            pids.push(pid);
        }
    }

    pub(super) fn untrack_pid(&self, pid: u32) {
        let mut pids = self
            .active_pids
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        pids.retain(|existing| *existing != pid);
    }

    pub(super) async fn ensure_server(
        &self,
        server_key: &ServerKey,
        usage_push: Option<UsagePushCallback>,
    ) -> Result<Arc<CodexRpcClient>, ClaudeError> {
        let mut servers = self.servers.lock().await;
        if let Some(entry) = servers.get_mut(server_key) {
            if let Some(client) = &entry.client {
                if client.is_alive() {
                    entry.state = ServerLifecycleState::Ready;
                    entry.last_used = Instant::now();
                    if let Some(cb) = usage_push {
                        client.set_global_usage_callback(cb);
                    }
                    return Ok(Arc::clone(client));
                }
            }
            if let Some(old_pid) = entry.client.as_ref().and_then(|c| c.pid()) {
                self.untrack_pid(old_pid);
            }
        }

        servers.insert(
            server_key.clone(),
            ServerEntry {
                state: ServerLifecycleState::Starting,
                client: None,
                last_used: Instant::now(),
            },
        );
        drop(servers);

        let client = CodexRpcClient::spawn(&server_key.program, &server_key.user_args, None)?;
        if let Some(pid) = client.pid() {
            self.track_pid(pid);
        }
        if let Some(cb) = usage_push {
            client.set_global_usage_callback(cb);
        }
        if let Err(err) = client.initialize(self.config.handshake_timeout).await {
            if let Some(pid) = client.pid() {
                self.untrack_pid(pid);
            }
            client.shutdown_sync();
            let mut servers = self.servers.lock().await;
            if let Some(entry) = servers.get_mut(server_key) {
                entry.state = ServerLifecycleState::Closed;
                entry.client = None;
            }
            return Err(err);
        }

        let mut servers = self.servers.lock().await;
        servers.insert(
            server_key.clone(),
            ServerEntry {
                state: ServerLifecycleState::Ready,
                client: Some(Arc::clone(&client)),
                last_used: Instant::now(),
            },
        );
        Ok(client)
    }

    pub(super) async fn existing_server(
        &self,
        server_key: &ServerKey,
    ) -> Option<Arc<CodexRpcClient>> {
        let servers = self.servers.lock().await;
        servers
            .get(server_key)
            .and_then(|entry| entry.client.as_ref())
            .filter(|client| client.is_alive())
            .cloned()
    }

    pub(super) async fn touch_server(&self, server_key: &ServerKey, now: Instant) {
        let mut servers = self.servers.lock().await;
        if let Some(entry) = servers.get_mut(server_key) {
            entry.last_used = now;
            if entry.state == ServerLifecycleState::Ready {
                entry.state = ServerLifecycleState::Idle;
            }
        }
    }

    pub async fn list_models(
        &self,
        program: &Path,
        user_args: &[String],
    ) -> Result<Vec<String>, ClaudeError> {
        let server_key = ServerKey::new(program, user_args);
        let client = self.ensure_server(&server_key, None).await?;
        let models = client.model_list(self.config.rpc_timeout).await?;
        self.touch_server(&server_key, Instant::now()).await;
        Ok(models)
    }

    pub async fn read_rate_limits(
        &self,
        program: &Path,
        user_args: &[String],
        now_ms: u64,
    ) -> Result<Option<ProviderPlanUsage>, ClaudeError> {
        let server_key = ServerKey::new(program, user_args);
        let Some(client) = self.existing_server(&server_key).await else {
            return Ok(None);
        };
        let usage = client
            .read_rate_limits(now_ms, self.config.rpc_timeout)
            .await?;
        self.touch_server(&server_key, Instant::now()).await;
        Ok(usage)
    }
}
