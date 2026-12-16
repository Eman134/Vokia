use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::config::{RelayEndpoint, VokiaMcpBridge};
use super::manager::McpRelayManager;
use super::state::RelayState;
use crate::mcp::registry::Token;
use crate::mcp::SERVER_NAME;

pub struct RelaySessionGuard {
    manager: Arc<McpRelayManager>,
    dir: PathBuf,
    state: Arc<RelayState>,
    token: Token,
}

impl RelaySessionGuard {
    pub(super) fn new(
        manager: Arc<McpRelayManager>,
        dir: PathBuf,
        state: Arc<RelayState>,
        token: Token,
    ) -> Self {
        Self {
            manager,
            dir,
            state,
            token,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn port(&self) -> u16 {
        self.state.port()
    }

    pub fn token(&self) -> &str {
        self.token.as_str()
    }

    pub fn update_vokia_bridge(&self, bridge: Option<VokiaMcpBridge>) {
        self.state.update_vokia_bridge(&self.token, bridge);
    }

    #[allow(dead_code)]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn vokia_url(&self) -> String {
        self.url_for(SERVER_NAME)
    }

    pub fn url_for(&self, server_name: &str) -> String {
        format!("http://{}/mcp/{server_name}", self.state.host())
    }

    pub fn endpoint(&self) -> RelayEndpoint {
        let mut server_urls = BTreeMap::new();
        server_urls.insert(SERVER_NAME.to_string(), self.vokia_url());
        for name in self.state.stdio_server_names() {
            let url = self.url_for(&name);
            server_urls.insert(name, url);
        }
        RelayEndpoint {
            vokia_url: self.vokia_url(),
            token: self.token().to_string(),
            server_urls,
        }
    }
}

impl Drop for RelaySessionGuard {
    fn drop(&mut self) {
        self.state.close_session(&self.token);
        self.manager.release_directory(&self.dir);
    }
}
