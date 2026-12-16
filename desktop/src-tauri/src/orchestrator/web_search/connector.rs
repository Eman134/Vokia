use std::time::Duration;

use serde_json::json;
use tokio::time::timeout;

use super::response::{contains_captcha_marker, parse_search_response, WebSearchResponse};
use super::settings::McpSearchConnectorConfig;
use super::texts::{captcha_blocked_error, connector_timeout_error};
use crate::i18n::Locale;
use crate::mcp::McpToolClient;

const MCP_CONNECTOR_TIMEOUT_SECS: u64 = 30;
const DEFAULT_SEARCH_TOOL: &str = "web_search";
const PREFERRED_TOOL_HINTS: [&str; 7] =
    ["search", "web", "query", "docs", "brave", "exa", "tavily"];

pub(super) async fn run_mcp_connector_search(
    locale: Locale,
    connector: &McpSearchConnectorConfig,
    query: &str,
    step_label: &str,
) -> Result<WebSearchResponse, String> {
    let raw_text = timeout(
        Duration::from_secs(MCP_CONNECTOR_TIMEOUT_SECS),
        call_connector(connector, query),
    )
    .await
    .map_err(|_| connector_timeout_error(locale))??;
    if contains_captcha_marker(&raw_text) {
        return Err(captcha_blocked_error(locale));
    }
    Ok(parse_search_response(
        query,
        &raw_text,
        &connector.backend_label(),
        step_label,
    ))
}

async fn call_connector(
    connector: &McpSearchConnectorConfig,
    query: &str,
) -> Result<String, String> {
    let mut client = McpToolClient::connect(&connector.server()).await?;
    let result = call_search_tool(&mut client, connector.tool_name.as_deref(), query).await;
    client.close().await;
    result
}

async fn call_search_tool(
    client: &mut McpToolClient,
    tool_name: Option<&str>,
    query: &str,
) -> Result<String, String> {
    let tool = match tool_name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => name.to_string(),
        None => {
            let names = client.list_tool_names().await?;
            pick_search_tool_name(&names)
                .unwrap_or(DEFAULT_SEARCH_TOOL)
                .to_string()
        }
    };
    client.call_tool(&tool, json!({ "query": query })).await
}

fn pick_search_tool_name(names: &[String]) -> Option<&str> {
    PREFERRED_TOOL_HINTS
        .iter()
        .find_map(|needle| {
            names
                .iter()
                .find(|name| name.to_ascii_lowercase().contains(needle))
        })
        .or_else(|| names.first())
        .map(String::as_str)
}
