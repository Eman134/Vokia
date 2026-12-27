use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex, PoisonError};

use axum::http::header::{AUTHORIZATION, HOST, ORIGIN};
use axum::http::{HeaderMap, StatusCode};
use serde_json::Value;
use tokio::sync::Mutex as AsyncMutex;

use super::clients::StdioClients;
use super::config::{StdioMcpServerConfig, VokiaMcpBridge, BEARER_PREFIX};
use super::process::StdioMcpProcess;
use crate::i18n::Locale;
use crate::mcp::registry::{constant_time_eq, random_hex, Token};
use crate::mcp::{McpError, SERVER_NAME};
use crate::tool_limits::TOOL_CALL_LIMIT;

const TOKEN_BYTES: usize = 32;

pub(super) struct RelayState {
    port: u16,
    // Um token por sessão: agentes da mesma pasta dividem o relay, mas cada um chega ao Vokia com a própria identidade.
    sessions: StdMutex<HashMap<String, Option<VokiaMcpBridge>>>,
    stdio_configs: StdMutex<HashMap<String, StdioMcpServerConfig>>,
    stdio_clients: AsyncMutex<StdioClients>,
    http_client: reqwest::Client,
    closed: AtomicBool,
    // Idioma da sessão mais recente: os erros do relay chegam ao agente que a abriu.
    locale: StdMutex<Locale>,
}

pub(super) struct RelaySession {
    pub id: String,
    pub bridge: Option<VokiaMcpBridge>,
}

impl RelayState {
    pub(super) fn new(port: u16, stdio_servers: Vec<StdioMcpServerConfig>, locale: Locale) -> Self {
        crate::tls::install_crypto_provider();
        let state = Self {
            port,
            sessions: StdMutex::new(HashMap::new()),
            stdio_configs: StdMutex::new(HashMap::new()),
            stdio_clients: AsyncMutex::new(StdioClients::default()),
            http_client: reqwest::Client::builder()
                .timeout(TOOL_CALL_LIMIT)
                .build()
                .unwrap_or_default(),
            closed: AtomicBool::new(false),
            locale: StdMutex::new(locale),
        };
        state.merge_stdio_configs(stdio_servers);
        state
    }

    pub(super) fn port(&self) -> u16 {
        self.port
    }

    pub(super) fn host(&self) -> String {
        format!("{}:{}", Ipv4Addr::LOCALHOST, self.port)
    }

    pub(super) fn http_client(&self) -> &reqwest::Client {
        &self.http_client
    }

    pub(super) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    pub(super) fn mark_closed(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    pub(super) fn locale(&self) -> Locale {
        *self.locale.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn authorize(
        &self,
        headers: &HeaderMap,
    ) -> Result<RelaySession, StatusCode> {
        let host_matches = headers
            .get(HOST)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|host| host == self.host());
        if !host_matches || headers.contains_key(ORIGIN) {
            return Err(StatusCode::FORBIDDEN);
        }
        let presented = headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix(BEARER_PREFIX))
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        sessions
            .iter()
            .find(|(token, _)| constant_time_eq(presented.as_bytes(), token.as_bytes()))
            .map(|(token, bridge)| RelaySession { id: token.clone(), bridge: bridge.clone() })
            .ok_or(StatusCode::UNAUTHORIZED)
    }

    pub(super) fn open_session(
        &self,
        bridge: Option<VokiaMcpBridge>,
        locale: Locale,
    ) -> Result<Token, McpError> {
        let token = Token::from_raw(random_hex(TOKEN_BYTES).map_err(McpError::Randomness)?);
        self.sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(token.as_str().to_string(), bridge);
        *self.locale.lock().unwrap_or_else(PoisonError::into_inner) = locale;
        Ok(token)
    }

    pub(super) fn update_vokia_bridge(&self, token: &Token, bridge: Option<VokiaMcpBridge>) {
        if let Some(next) = bridge {
            self.sessions
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(token.as_str().to_string(), Some(next));
        }
    }

    pub(super) fn close_session(&self, token: &Token) {
        self.sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(token.as_str());
    }

    pub(super) fn merge_stdio_configs(&self, configs: Vec<StdioMcpServerConfig>) {
        let mut guard = self
            .stdio_configs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for cfg in configs
            .into_iter()
            .filter(|cfg| !cfg.name.trim().is_empty() && cfg.name != SERVER_NAME)
        {
            guard.insert(cfg.name.clone(), cfg);
        }
    }

    pub(super) fn stdio_config(&self, name: &str) -> Option<StdioMcpServerConfig> {
        self.stdio_configs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(name)
            .cloned()
    }

    pub(super) fn stdio_server_names(&self) -> Vec<String> {
        self.stdio_configs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .keys()
            .cloned()
            .collect()
    }

    pub(super) async fn stdio_client(&self, cfg: &StdioMcpServerConfig) -> Result<Arc<StdioMcpProcess>, String> {
        self.stdio_clients.lock().await.client(cfg, self.locale())
    }

    pub(super) async fn remember_initialize(&self, server: &str, params: Value) {
        self.stdio_clients.lock().await.remember_initialize(server, params);
    }

    pub(super) async fn initialize_params(&self, server: &str) -> Option<Value> {
        self.stdio_clients.lock().await.initialize_params(server)
    }

    pub(super) async fn shutdown(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        let clients = self.stdio_clients.lock().await.drain();
        for client in clients {
            client.terminate();
        }
    }
}
