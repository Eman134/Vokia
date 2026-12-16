use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::store::registry;
use crate::i18n::{self, locale_from_app};
use crate::mcp::connections::{secret_owner, to_external, McpConnection};
use crate::mcp::McpToolClient;

const TEST_TIMEOUT: Duration = Duration::from_secs(25);
const TEST_TOOLS_SHOWN: usize = 60;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TestMcpConnectionArgs {
    pub connection: McpConnection,
    #[serde(default)]
    pub secrets: BTreeMap<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TestResult {
    pub(super) tool_count: usize,
    pub(super) tools: Vec<String>,
    elapsed_ms: u64,
}

pub(crate) async fn test_mcp_connection_exec(
    app: &AppHandle,
    args: TestMcpConnectionArgs,
) -> Result<TestResult, String> {
    let locale = locale_from_app(app);
    args.connection.validate()?;
    let mut secrets = registry(app)?.resolve_env_for_provider(&secret_owner(&args.connection.id));
    secrets.extend(
        args.secrets
            .into_iter()
            .filter(|(_, value)| !value.trim().is_empty()),
    );
    let server = to_external(&args.connection, &secrets).ok_or_else(|| {
        i18n::text(locale, "commandsExt.mcpConnections.incompleteConnection").to_string()
    })?;
    let started = Instant::now();
    let tools = tokio::time::timeout(TEST_TIMEOUT, async {
        let mut client = McpToolClient::connect(&server).await?;
        let listed = client.list_tool_names().await;
        client.close().await;
        listed
    })
    .await
    .map_err(|_| i18n::text(locale, "commandsExt.mcpConnections.timeout").to_string())??;
    Ok(TestResult {
        tool_count: tools.len(),
        tools: tools.into_iter().take(TEST_TOOLS_SHOWN).collect(),
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}

#[tauri::command]
pub async fn test_mcp_connection(
    app: AppHandle,
    connection: McpConnection,
    secrets: Option<BTreeMap<String, String>>,
) -> Result<TestResult, String> {
    test_mcp_connection_exec(
        &app,
        TestMcpConnectionArgs {
            connection,
            secrets: secrets.unwrap_or_default(),
        },
    )
    .await
}
