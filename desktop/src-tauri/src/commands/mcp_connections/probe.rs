use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::store::registry;
use crate::db::DbState;
use crate::i18n::{self, locale_from_app};
use crate::mcp::connections::{secret_owner, to_external, McpConnection, McpConnectionsConfig};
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
    // Só reutiliza segredos do cofre se o alvo bater com uma conexão já consentida salva no banco,
    // evitando exfiltração de tokens ao trocar a URL/comando mantendo o mesmo `id`.
    let can_reuse_vault = app
        .try_state::<DbState>()
        .and_then(|state| state.require().ok().map(|conn| McpConnectionsConfig::load(conn)))
        .and_then(|cfg| {
            cfg.servers
                .into_iter()
                .find(|saved| saved.id == args.connection.id)
        })
        .is_some_and(|saved| saved.consented_at.is_some() && saved.same_target(&args.connection));
    let mut secrets = if can_reuse_vault {
        registry(app)?.resolve_env_for_provider(&secret_owner(&args.connection.id))
    } else {
        BTreeMap::new()
    };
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
