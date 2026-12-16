use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::db::{Db, SETTING_WEB_SEARCH};
use crate::mcp::{ExternalMcpServer, StdioMcpServerConfig};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebSearchMode {
    #[default]
    AuxiliaryProvider,
    McpConnector,
    Disabled,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpSearchConnectorConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(default)]
    pub server_name: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

impl McpSearchConnectorConfig {
    pub(super) fn server(&self) -> ExternalMcpServer {
        let name = self.server_name.trim().to_string();
        match self
            .url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
        {
            Some(url) => ExternalMcpServer::Http {
                name,
                url: url.to_string(),
                bearer_token: None,
            },
            None => ExternalMcpServer::Stdio(StdioMcpServerConfig {
                name,
                command: self.command.trim().to_string(),
                args: self.args.clone(),
                env: self.env.clone(),
                cwd: None,
            }),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.command.trim().is_empty()
            || self
                .url
                .as_deref()
                .is_some_and(|url| !url.trim().is_empty())
    }

    pub(super) fn backend_label(&self) -> String {
        match self.server_name.trim() {
            "" => format!("mcp:{}", self.preset.as_deref().unwrap_or("custom")),
            name => format!("mcp:{name}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebSearchSettings {
    #[serde(default)]
    pub mode: WebSearchMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auxiliary_provider_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_connector: Option<McpSearchConnectorConfig>,
}

impl Default for WebSearchSettings {
    fn default() -> Self {
        Self {
            mode: WebSearchMode::AuxiliaryProvider,
            auxiliary_provider_id: None,
            mcp_connector: None,
        }
    }
}

pub fn load_web_search_settings(db: &Db) -> WebSearchSettings {
    let Ok(settings) = db.load_settings() else {
        return WebSearchSettings::default();
    };
    let Some(raw) = settings.get(SETTING_WEB_SEARCH) else {
        return WebSearchSettings::default();
    };
    serde_json::from_str::<WebSearchSettings>(raw).unwrap_or_default()
}
