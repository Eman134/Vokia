use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex, PoisonError};

use tokio::sync::oneshot;

use super::config::{StdioMcpServerConfig, VokiaMcpBridge};
use super::guard::RelaySessionGuard;
use super::server::start_relay_server;
use super::state::RelayState;
use crate::i18n::Locale;
use crate::mcp::McpError;

struct RelayEntry {
    state: Arc<RelayState>,
    shutdown_tx: Option<oneshot::Sender<()>>,
    session_count: usize,
}

impl RelayEntry {
    // Para o servidor HTTP e derruba os processos stdio; sem runtime, só marca como fechado.
    fn stop(mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        let state = self.state;
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                state.shutdown().await;
            });
        } else {
            state.mark_closed();
        }
    }
}

#[derive(Default)]
pub struct McpRelayManager {
    entries: StdMutex<HashMap<PathBuf, RelayEntry>>,
}

fn normalize_dir_key(dir: &Path) -> PathBuf {
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())
}

impl McpRelayManager {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub async fn acquire_for_directory(
        self: &Arc<Self>,
        dir: &Path,
        vokia_bridge: Option<VokiaMcpBridge>,
        stdio_servers: Vec<StdioMcpServerConfig>,
        locale: Locale,
    ) -> Result<RelaySessionGuard, McpError> {
        let key = normalize_dir_key(dir);
        {
            let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(guard) =
                self.join_live(&mut entries, &key, &vokia_bridge, &stdio_servers, locale)?
            {
                return Ok(guard);
            }
        }

        let (state, shutdown_tx) = start_relay_server(stdio_servers.clone(), locale).await?;
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        // Outra sessão pode ter subido o relay do mesmo diretório enquanto este fazia o bind.
        if let Some(guard) =
            self.join_live(&mut entries, &key, &vokia_bridge, &stdio_servers, locale)?
        {
            let _ = shutdown_tx.send(());
            return Ok(guard);
        }
        let token = state.open_session(vokia_bridge, locale)?;
        entries.insert(
            key.clone(),
            RelayEntry {
                state: Arc::clone(&state),
                shutdown_tx: Some(shutdown_tx),
                session_count: 1,
            },
        );
        Ok(RelaySessionGuard::new(Arc::clone(self), key, state, token))
    }

    fn join_live(
        self: &Arc<Self>,
        entries: &mut HashMap<PathBuf, RelayEntry>,
        key: &Path,
        bridge: &Option<VokiaMcpBridge>,
        stdio_servers: &[StdioMcpServerConfig],
        locale: Locale,
    ) -> Result<Option<RelaySessionGuard>, McpError> {
        let Some(entry) = entries
            .get_mut(key)
            .filter(|entry| !entry.state.is_closed())
        else {
            return Ok(None);
        };
        let token = entry.state.open_session(bridge.clone(), locale)?;
        entry.session_count += 1;
        entry.state.merge_stdio_configs(stdio_servers.to_vec());
        Ok(Some(RelaySessionGuard::new(
            Arc::clone(self),
            key.to_path_buf(),
            Arc::clone(&entry.state),
            token,
        )))
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn active_directories(&self) -> usize {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn session_count_for(&self, dir: &Path) -> usize {
        let key = normalize_dir_key(dir);
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .map_or(0, |entry| entry.session_count)
    }

    pub fn shutdown_all(&self) {
        let drained: Vec<RelayEntry> = self
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain()
            .map(|(_, v)| v)
            .collect();
        drained.into_iter().for_each(RelayEntry::stop);
    }

    pub(super) fn release_directory(&self, key: &Path) {
        let removed = {
            let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
            let last_session = entries.get_mut(key).is_some_and(|entry| {
                entry.session_count = entry.session_count.saturating_sub(1);
                entry.session_count == 0
            });
            if last_session {
                entries.remove(key)
            } else {
                None
            }
        };
        if let Some(entry) = removed {
            entry.stop();
        }
    }
}
