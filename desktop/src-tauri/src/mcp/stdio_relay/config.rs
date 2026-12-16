use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub(super) const BEARER_PREFIX: &str = "Bearer ";
pub(super) const STDIO_CALL_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StdioMcpServerConfig {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub cwd: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct VokiaMcpBridge {
    pub url: String,
    pub token: String,
}

#[derive(Clone, Debug)]
pub struct RelayEndpoint {
    #[allow(dead_code)]
    pub vokia_url: String,
    pub token: String,
    pub server_urls: BTreeMap<String, String>,
}
