use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::claude::{ClaudeError, LiveSession, Reply};
use crate::mcp::{
    Binding, ShellAccess, ExchangeSlot, ExternalMcpServer, McpServer, McpSession, McpState,
    ToolScope, CONFIG_DIR,
};
use crate::permissions::{PermissionGate, PermissionLevel};

use super::call::AgentCall;
use super::settings::grants_per_session;
use super::super::console::ConsoleSink;
use super::super::error::FlowError;

// Cada abertura de sessão da CLI ganha Binding, token e arquivo próprios; `--resume` nunca reaproveita o token antigo.
pub(in crate::orchestrator) struct McpLaunch {
    pub(super) server: McpServer,
    pub(super) dir: PathBuf,
    pub(super) project_id: i64,
    pub(super) agent: Agent,
    pub(super) agent_name: String,
    pub(super) scope: ToolScope,
    pub(super) shell: Option<ShellLaunch>,
    pub(super) external: Vec<ExternalMcpServer>,
}

pub(super) struct ShellLaunch {
    pub(super) dir: PathBuf,
    pub(super) grant_per_session: bool,
}

pub(in crate::orchestrator) fn offers_shell(mcp: Option<&McpLaunch>) -> bool {
    mcp.is_some_and(|launch| launch.shell.is_some())
}

// A tool `shell` substitui o Bash nativo, que só o nível Liberado tinha.
pub(super) fn shell_dir(level: PermissionLevel, dir: &Path) -> Option<&Path> {
    (level == PermissionLevel::Liberado).then_some(dir)
}

impl McpLaunch {
    // Servidor fora do ar: o agente sobe sem MCP e sem regra de ferramentas.
    pub(in crate::orchestrator) fn new(
        app: &AppHandle,
        project_id: i64,
        agent: &Agent,
        agent_name: &str,
        scope: ToolScope,
        shell_dir: Option<&Path>,
    ) -> Result<Option<McpLaunch>, FlowError> {
        let state = app.state::<McpState>();
        let Some(server) = state.server() else {
            return Ok(None);
        };
        let data_dir = app.path().app_data_dir().map_err(FlowError::ArchivePath)?;
        let shell = match shell_dir {
            Some(dir) => Some(ShellLaunch {
                dir: dir.to_path_buf(),
                grant_per_session: grants_per_session(app)?,
            }),
            None => None,
        };
        Ok(Some(McpLaunch {
            server: server.clone(),
            dir: data_dir.join(CONFIG_DIR),
            project_id,
            agent: agent.clone(),
            agent_name: agent_name.to_string(),
            scope,
            shell,
            external: crate::firecrawl::session_server(app, project_id)
                .into_iter()
                .chain(crate::mcp::connections::session_servers(app, project_id))
                .collect(),
        }))
    }

    // Cada sessão da CLI começa sem autorizações de shell guardadas, como o Bash nativo.
    pub(super) fn shell_access(&self) -> Option<ShellAccess> {
        self.shell.as_ref().map(|shell| ShellAccess {
            dir: shell.dir.clone(),
            grant_per_session: shell.grant_per_session,
            granted: Arc::default(),
        })
    }

    pub(super) fn open(&self) -> Result<McpSession, ClaudeError> {
        let binding = Binding {
            project_id: self.project_id,
            agent: self.agent.clone(),
            agent_name: self.agent_name.clone(),
            slot: ExchangeSlot::default(),
            scope: self.scope,
            shell: self.shell_access(),
        };
        let mut session = self
            .server
            .open_session(&self.dir, binding)
            .map_err(|error| ClaudeError::Mcp(error.to_string()))?;
        session
            .attach_external(self.external.clone())
            .map_err(|error| ClaudeError::Mcp(error.to_string()))?;
        Ok(session)
    }

    pub(super) fn open_headless(&self) -> Result<McpSession, ClaudeError> {
        let binding = Binding {
            project_id: self.project_id,
            agent: self.agent.clone(),
            agent_name: self.agent_name.clone(),
            slot: ExchangeSlot::default(),
            scope: self.scope,
            shell: self.shell_access(),
        };
        let mut session = self
            .server
            .open_headless(binding)
            .map_err(|error| ClaudeError::Mcp(error.to_string()))?;
        session
            .attach_external(self.external.clone())
            .map_err(|error| ClaudeError::Mcp(error.to_string()))?;
        Ok(session)
    }
}

pub(in crate::orchestrator) fn open_mcp(call: &AgentCall) -> Result<Option<McpSession>, ClaudeError> {
    call.mcp.as_ref().map(McpLaunch::open).transpose()
}

pub(in crate::orchestrator) fn open_mcp_headless(call: &AgentCall) -> Result<Option<McpSession>, ClaudeError> {
    call.mcp.as_ref().map(McpLaunch::open_headless).transpose()
}

pub(in crate::orchestrator) async fn send_in_slot(
    live: &mut LiveSession,
    call: &AgentCall,
    message: &str,
    gate: &PermissionGate<'_>,
    console: &ConsoleSink<'_>,
) -> Result<Reply, ClaudeError> {
    let slot = live.exchange_slot().cloned();
    if let Some(slot) = &slot {
        slot.begin(call.item_id.as_deref(), call.channel_id, call.user_request.as_deref());
        if call.has_variables {
            slot.enable_variables();
        }
    }
    let reply = live
        .send(
            message,
            |request| gate.clone().decide(request),
            |line| console.record(line),
            |activity| console.live_activity(activity),
        )
        .await;
    if let Some(slot) = &slot {
        // Também na falha: o card já gravado numa tentativa que caiu continua precisando de confirmação.
        let outcome = slot.end();
        if let Ok(mut collected) = call.collected.lock() {
            collected.absorb(outcome);
        }
    }
    reply
}
