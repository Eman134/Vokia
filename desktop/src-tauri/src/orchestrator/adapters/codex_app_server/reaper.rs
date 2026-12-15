use std::path::Path;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use crate::agents::{is_agent_or_replica, Agent};
use crate::session_key::SessionKey;

use super::process::{ServerKey, terminate_process_tree};
use super::sessions::{CodexIdleSessions, CodexThreadEntry, ReapReport, ServerLifecycleState, ThreadLifecycleState};

pub(super) fn paths_match_or_descend(cwd: &Path, target: &Path) -> bool {
    let normalize = |p: &Path| {
        p.to_string_lossy()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_ascii_lowercase()
    };
    let a = normalize(cwd);
    let b = normalize(target);
    a == b || a.starts_with(&format!("{b}/"))
}
impl CodexIdleSessions {

    /// Executa coleta de ociosidade:
    /// 1) Envia `thread/unsubscribe` após 5 min sem turno ativo, aprovação pendente, pergunta aberta ou terminal em background (mantendo `thread_id` recuperável).
    /// 2) Encerra `codex app-server` após 30 min sem uso (preservando o cache MCP em memória antes disso).
    pub async fn reap_idle(
        &self,
        now: Instant,
        external_busy: impl Fn(&SessionKey) -> bool,
    ) -> ReapReport {
        let mut report = ReapReport::default();

        // 1. Identifica threads candidatas a unsubscribe (>= 5 min ociosas e sem travas).
        let to_unsubscribe: Vec<(SessionKey, ServerKey, String)> = {
            let threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            threads
                .values()
                .filter(|entry| {
                    entry.can_unsubscribe(
                        now,
                        self.config.thread_idle_timeout,
                        external_busy(&entry.key),
                    )
                })
                .map(|entry| {
                    (
                        entry.key.clone(),
                        entry.server_key.clone(),
                        entry.thread_id.clone(),
                    )
                })
                .collect()
        };

        for (session_key, server_key, thread_id) in to_unsubscribe {
            if let Some(client) = self.existing_server(&server_key).await {
                let _ = client
                    .thread_unsubscribe(&thread_id, Duration::from_secs(5))
                    .await;
            }
            let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(entry) = threads.get_mut(&session_key) {
                if !entry.is_protected_from_unload() && !external_busy(&session_key) {
                    entry.state = ThreadLifecycleState::Unloaded;
                    report.unsubscribed_threads.push(thread_id);
                }
            }
        }

        // 2. Identifica servidores ociosos >= 30 min sem nenhuma thread ativa ou protegida.
        let protected_servers: Vec<ServerKey> = {
            let threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            threads
                .values()
                .filter(|entry| {
                    entry.is_protected_from_unload() || external_busy(&entry.key)
                })
                .map(|entry| entry.server_key.clone())
                .collect()
        };

        let mut servers = self.servers.lock().await;
        let mut expired_keys = Vec::new();
        for (server_key, entry) in servers.iter() {
            if entry.client.is_none() || protected_servers.contains(server_key) {
                continue;
            }
            if now.saturating_duration_since(entry.last_used) >= self.config.server_idle_timeout {
                expired_keys.push(server_key.clone());
            }
        }

        for server_key in expired_keys {
            if let Some(entry) = servers.get_mut(&server_key) {
                if let Some(client) = entry.client.take() {
                    if let Some(pid) = client.pid() {
                        self.untrack_pid(pid);
                    }
                    client.shutdown_sync();
                }
                entry.state = ServerLifecycleState::Closed;
                report.closed_servers += 1;
            }
            // Threads deste servidor permanecem recuperáveis via thread/resume quando o servidor reabrir.
            let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            for thread in threads.values_mut() {
                if thread.server_key == server_key {
                    thread.state = ThreadLifecycleState::Unloaded;
                }
            }
        }

        report
    }

    pub async fn archive_matching(&self, predicate: impl Fn(&CodexThreadEntry) -> bool) -> usize {
        let targets: Vec<(SessionKey, ServerKey, String)> = {
            let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            let keys: Vec<SessionKey> = threads
                .iter()
                .filter(|(_, entry)| predicate(entry))
                .map(|(k, _)| k.clone())
                .collect();
            keys.into_iter()
                .filter_map(|key| {
                    threads
                        .remove(&key)
                        .map(|entry| (key, entry.server_key, entry.thread_id))
                })
                .collect()
        };

        let mut archived = 0usize;
        for (_, server_key, thread_id) in targets {
            if let Some(client) = self.existing_server(&server_key).await {
                let _ = client
                    .thread_archive(&thread_id, Duration::from_secs(5))
                    .await;
                archived += 1;
            }
        }
        archived
    }

    pub async fn archive_project(&self, project_id: i64) -> usize {
        self.archive_matching(|entry| entry.key.project_id == project_id)
            .await
    }

    pub async fn archive_agent(&self, agent: &Agent) -> usize {
        self.archive_matching(|entry| is_agent_or_replica(entry.key.agent.as_str(), agent))
            .await
    }

    pub async fn archive_worktree(
        &self,
        project_id: i64,
        item_id: &str,
        worktree_path: Option<&Path>,
    ) -> usize {
        self.archive_matching(|entry| {
            if entry.key.project_id != project_id {
                return false;
            }
            let same_item = entry.item_id.as_deref() == Some(item_id);
            let same_path = worktree_path.is_some_and(|target| {
                entry
                    .cwd
                    .as_deref()
                    .is_some_and(|cwd| paths_match_or_descend(cwd, target))
            });
            same_item || same_path
        })
        .await
    }

    pub async fn archive_all(&self) -> usize {
        self.archive_matching(|_| true).await
    }

    /// Encerramento síncrono de toda a árvore de processos no shutdown do Vokia.
    pub fn shutdown_all_sync(&self) {
        let pids: Vec<u32> = {
            let mut guard = self
                .active_pids
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *guard)
        };
        for pid in pids {
            terminate_process_tree(pid);
        }
        if let Ok(mut servers) = self.servers.try_lock() {
            for entry in servers.values_mut() {
                if let Some(client) = entry.client.take() {
                    client.shutdown_sync();
                }
                entry.state = ServerLifecycleState::Closed;
            }
        }
        let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
        threads.clear();
    }
}
