use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value as Json};

use crate::claude::{
    Access, ClaudeError,
};
use crate::mcp::McpRelayManager;
use crate::providers::ProviderConfig;

use super::prompt::run_acp_prompt;
use super::session::{ACP_RPC_TIMEOUT, AcpLaunch, open_acp_session};
use super::super::flavor::{
    DiscoveredModel,
};
use super::super::transport::AcpTransport;

pub async fn discover_acp_models(
    program: &Path,
    user_args: &[String],
    provider: Option<&ProviderConfig>,
    relay_manager: &Arc<McpRelayManager>,
) -> Result<Vec<String>, ClaudeError> {
    let (handle, _, _) = open_acp_session(
        AcpLaunch {
            program,
            user_args,
            model: "",
            access: Access::TextOnly,
            provider,
            mcp_session: None,
            stdio_servers: Vec::new(),
            persisted_session_id: None,
            pid_sink: None,
        },
        relay_manager,
    )
    .await?;

    let mut models = query_model_list(&handle.transport).await?;
    if models.is_empty() {
        if let Some(delay) = handle.flavor.relist_delay() {
            tokio::time::sleep(delay).await;
            models = query_model_list(&handle.transport).await?;
        }
    }
    let sorted = handle.flavor.sort_models(models);
    handle.terminate();
    Ok(sorted)
}

pub(super) async fn query_model_list(transport: &AcpTransport) -> Result<Vec<DiscoveredModel>, ClaudeError> {
    let res = transport
        .request("model/list", json!({}), ACP_RPC_TIMEOUT)
        .await
        .map_err(ClaudeError::from)?;
    let arr = res
        .get("models")
        .or_else(|| res.get("data"))
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(id) = item
            .as_str()
            .or_else(|| item.get("id").and_then(Json::as_str))
            .or_else(|| item.get("modelId").and_then(Json::as_str))
            .or_else(|| item.get("name").and_then(Json::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let is_free = item.get("isFree").and_then(Json::as_bool) == Some(true)
            || item.get("free").and_then(Json::as_bool) == Some(true)
            || item
                .pointer("/pricing/prompt")
                .and_then(Json::as_f64)
                .is_some_and(|p| p == 0.0);
        out.push(DiscoveredModel {
            id: id.to_string(),
            is_free,
        });
    }
    Ok(out)
}

pub async fn test_acp_connection(
    program: &Path,
    user_args: &[String],
    model: &str,
    config: &ProviderConfig,
    limit: Duration,
    relay_manager: &Arc<McpRelayManager>,
) -> Result<String, ClaudeError> {
    let fut = async {
        let (mut handle, _, _) = open_acp_session(
            AcpLaunch {
                program,
                user_args,
                model,
                access: Access::TextOnly,
                provider: Some(config),
                mcp_session: None,
                stdio_servers: Vec::new(),
                persisted_session_id: None,
                pid_sink: None,
            },
            relay_manager,
        )
        .await?;
        let reply = run_acp_prompt(
            &mut handle,
            Access::TextOnly,
            "Responda apenas OK.",
            None,
            None,
        )
        .await;
        handle.terminate();
        reply.map(|r| r.text)
    };
    tokio::time::timeout(limit, fut)
        .await
        .map_err(|_| ClaudeError::Timeout(limit))?
}
