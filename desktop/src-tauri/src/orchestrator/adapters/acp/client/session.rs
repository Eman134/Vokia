use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU32;
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tokio::sync::Mutex as AsyncMutex;

use crate::claude::{Access, ClaudeError};
use crate::i18n::Locale;
use crate::mcp::{
    ExternalMcpServer, McpRelayManager, McpSession, RelaySessionGuard, StdioMcpServerConfig,
    VokiaMcpBridge,
};
use crate::providers::ProviderConfig;

use super::super::flavor::{build_acp_mcp_servers, resolve_flavor, AcpFlavor};
use super::super::transport::AcpTransport;
use super::session_setup::{open_or_resume_session, set_session_model, RecoveryHandoff};

pub const ACP_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(60);
pub const ACP_RPC_TIMEOUT: Duration = Duration::from_secs(30);

pub struct AcpSessionHandle {
    pub transport: AcpTransport,
    pub flavor: Box<dyn AcpFlavor>,
    pub provider: Option<ProviderConfig>,
    pub model: String,
    pub session_id: String,
    pub cwd: PathBuf,
    pub relay_guard: Option<RelaySessionGuard>,
    pub external_servers: Vec<ExternalMcpServer>,
    pub unread_steers: Vec<String>,
    pub unsent_background_turns: Vec<String>,
    pub wakes_after_prompt_ends: bool,
    pub context_tokens_used: u64,
    pub context_tokens_limit: Option<u64>,
    pub last_work_steps: Vec<String>,
    pub locale: Locale,
}

impl AcpSessionHandle {
    pub fn is_alive(&self) -> bool {
        self.transport.is_alive()
    }

    pub fn terminate(&self) {
        self.transport.terminate();
    }

    pub fn needs_context_rotation(&self) -> bool {
        if !self.flavor.supports_context_rotation() {
            return false;
        }
        let Some(limit) = self.context_tokens_limit else {
            return false;
        };
        limit > 0 && self.context_tokens_used.saturating_mul(100) >= limit.saturating_mul(85)
    }
}

const ACP_PROTOCOL_VERSION: u32 = 1;
const ACP_CLIENT_NAME: &str = "vokia";
const ACP_TEMP_DIR: &str = "vokia-acp";

// Como abrir o processo ACP de um agente: programa, modelo, acesso ao projeto e servidores MCP a repassar.
pub struct AcpLaunch<'a> {
    pub program: &'a Path,
    pub user_args: &'a [String],
    pub model: &'a str,
    pub access: Access<'a>,
    pub provider: Option<&'a ProviderConfig>,
    pub mcp_session: Option<&'a McpSession>,
    pub stdio_servers: Vec<StdioMcpServerConfig>,
    pub persisted_session_id: Option<&'a str>,
    pub pid_sink: Option<&'a AtomicU32>,
}

// Devolve a sessão, se ela foi retomada e, quando a retomada falhou, o repasse do trabalho anterior.
pub async fn open_acp_session(
    launch: AcpLaunch<'_>,
    relay_manager: &Arc<McpRelayManager>,
) -> Result<(AcpSessionHandle, bool, Option<String>), ClaudeError> {
    let AcpLaunch {
        program,
        user_args,
        model,
        access,
        provider,
        mcp_session,
        stdio_servers,
        persisted_session_id,
        pid_sink,
    } = launch;
    let flavor = resolve_flavor(provider, program);
    let locale = mcp_session.map(McpSession::locale).unwrap_or_default();
    let cwd = resolve_cwd(access);
    let external_servers = mcp_session
        .map(|s| s.external_servers().to_vec())
        .unwrap_or_default();
    let relay_guard = acquire_relay(
        &cwd,
        mcp_session,
        stdio_servers,
        &external_servers,
        relay_manager,
        locale,
    )
    .await?;
    let relay_endpoint = relay_guard.as_ref().map(RelaySessionGuard::endpoint);
    let temp_dir = std::env::temp_dir().join(ACP_TEMP_DIR);
    let mut spec = flavor.build_spawn_spec(
        provider.map(|p| p.id.as_str()).unwrap_or(""),
        program,
        user_args,
        access,
        relay_endpoint.as_ref(),
        &temp_dir,
    )?;
    if let (Some(endpoint), Some(cli_path)) = (
        relay_endpoint.as_ref(),
        crate::orchestrator::adapters::resolve_vokia_cli_path(),
    ) {
        crate::orchestrator::adapters::inject_vokia_cli_env_parts(
            &mut spec.command,
            &endpoint.vokia_url,
            &endpoint.token,
            &cli_path,
            locale,
        );
    }
    let transport = AcpTransport::spawn(spec, pid_sink)?;
    initialize(&transport).await?;

    let mcp_servers = build_acp_mcp_servers(relay_endpoint.as_ref(), &external_servers);
    let (session_id, resumed, recovery_handoff) = open_or_resume_session(
        &transport,
        flavor.as_ref(),
        &cwd,
        &mcp_servers,
        persisted_session_id,
        &RecoveryHandoff {
            provider,
            model,
            work_steps_blocks: &[],
            locale,
        },
    )
    .await?;
    if !model.trim().is_empty() {
        let _ = set_session_model(&transport, &session_id, model).await;
    }

    let handle = AcpSessionHandle {
        transport,
        flavor,
        provider: provider.cloned(),
        model: model.to_string(),
        session_id,
        cwd,
        relay_guard,
        external_servers,
        unread_steers: Vec::new(),
        unsent_background_turns: Vec::new(),
        wakes_after_prompt_ends: false,
        context_tokens_used: 0,
        context_tokens_limit: None,
        last_work_steps: Vec::new(),
        locale,
    };
    Ok((handle, resumed, recovery_handoff))
}

// O relay do diretório serve a ponte MCP do Vokia e os servidores stdio; sem nenhum dos dois, não sobe.
async fn acquire_relay(
    cwd: &Path,
    mcp_session: Option<&McpSession>,
    mut stdio_servers: Vec<StdioMcpServerConfig>,
    external_servers: &[ExternalMcpServer],
    relay_manager: &Arc<McpRelayManager>,
    locale: Locale,
) -> Result<Option<RelaySessionGuard>, ClaudeError> {
    let vokia_bridge = mcp_session.map(|s| VokiaMcpBridge {
        url: s.url().to_string(),
        token: s.token().to_string(),
    });
    stdio_servers.extend(external_servers.iter().filter_map(|server| match server {
        ExternalMcpServer::Stdio(config) => Some(config.clone()),
        ExternalMcpServer::Http { .. } => None,
    }));
    if vokia_bridge.is_none() && stdio_servers.is_empty() {
        return Ok(None);
    }
    relay_manager
        .acquire_for_directory(cwd, vokia_bridge, stdio_servers, locale)
        .await
        .map(Some)
        .map_err(|err| ClaudeError::Mcp(err.to_string()))
}

async fn initialize(transport: &AcpTransport) -> Result<(), ClaudeError> {
    let params = json!({
        "protocolVersion": ACP_PROTOCOL_VERSION,
        "clientInfo": {
            "name": ACP_CLIENT_NAME,
            "version": env!("CARGO_PKG_VERSION"),
        },
        "clientCapabilities": {
            "fs": {
                "readTextFile": false,
                "writeTextFile": false
            },
            "terminal": true
        }
    });
    transport
        .request("initialize", params, ACP_HANDSHAKE_TIMEOUT)
        .await
        .map_err(ClaudeError::from)?;
    Ok(())
}

pub(super) fn drain_incoming(transport: &AcpTransport) {
    while transport.try_recv_incoming().is_some() {}
}

pub(super) fn resolve_cwd(access: Access<'_>) -> PathBuf {
    match access {
        Access::Project(p) => p.dir.to_path_buf(),
        Access::TextOnly | Access::Isolated => std::env::temp_dir(),
    }
}

pub type SharedAcpSession = Arc<AsyncMutex<AcpSessionHandle>>;
