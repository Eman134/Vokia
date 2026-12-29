use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tokio::process::Command;

use crate::claude::{Access, ClaudeError, Reply};
use crate::i18n::{format, Locale};
use crate::mcp::McpSession;
use crate::orchestrator::agent_session::{open_mcp_headless, AgentCall};
use crate::permissions::ExecutionMode;
use crate::providers::ToolTransport;

// `productName` do tauri.conf.json.
const LINUX_RESOURCE_DIR: &str = "Vokia";

const SANDBOX_BLOCK_SIGNS: [&str; 5] = [
    "127.0.0.1",
    "connection refused",
    "permission denied",
    "sandbox",
    "network",
];

pub(crate) fn resolve_vokia_cli_path() -> Option<PathBuf> {
    static CLI_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    CLI_PATH.get_or_init(locate_vokia_cli).clone()
}

fn locate_vokia_cli() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    locate_beside(exe.parent()?)
}

// Recursos do Tauri: ao lado do executável no Windows, `Resources` no macOS e `lib/<produto>` no deb e AppImage.
fn locate_beside(dir: &Path) -> Option<PathBuf> {
    let bin = if cfg!(windows) {
        "vokia-cli.exe"
    } else {
        "vokia-cli"
    };
    let prefix = dir.parent();
    [
        Some(dir.to_path_buf()),
        Some(dir.join("resources")),
        prefix.map(|prefix| prefix.join("Resources")),
        prefix.map(|prefix| prefix.join("lib").join(LINUX_RESOURCE_DIR)),
    ]
    .into_iter()
    .flatten()
    .map(|candidate| candidate.join(bin))
    .find(|candidate| candidate.is_file())
}

pub(crate) fn inject_vokia_cli_env(command: &mut Command, session: &McpSession, cli_path: &Path) {
    inject_vokia_cli_env_parts(
        command,
        session.url(),
        session.token(),
        cli_path,
        session.locale(),
    );
}

/// Injeta `VOKIA_URL`, `VOKIA_TOKEN`, `VOKIA_LOCALE` e, se o binário existir, `VOKIA_CLI` + `PATH`
/// sempre que houver uma sessão MCP ativa, permitindo uso de `vokia-cli` também em provedores MCP.
pub(crate) fn inject_optional_vokia_env(command: &mut Command, mcp: Option<&McpSession>) {
    let Some(session) = mcp else {
        return;
    };
    if let Some(cli_path) = resolve_vokia_cli_path() {
        inject_vokia_cli_env(command, session, &cli_path);
    } else {
        command.env("VOKIA_URL", session.url());
        command.env("VOKIA_LOCALE", session.locale().tag());
        command.env("VOKIA_TOKEN", session.token());
    }
}

pub(crate) fn inject_vokia_cli_env_parts(
    command: &mut Command,
    url: &str,
    token: &str,
    cli_path: &Path,
    locale: Locale,
) {
    command.env("VOKIA_URL", url);
    command.env("VOKIA_LOCALE", locale.tag());
    command.env("VOKIA_TOKEN", token);
    command.env("VOKIA_CLI", cli_path);
    if let Some(bin_dir) = cli_path.parent() {
        let existing = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![bin_dir.to_path_buf()];
        paths.extend(std::env::split_paths(&existing));
        if let Ok(joined) = std::env::join_paths(paths) {
            command.env("PATH", joined);
        }
    }
}

/// Sessão MCP headless e binário do `vokia-cli` de um turno de provedor sem MCP nativo.
pub(super) struct VokiaCliTurn {
    session: Option<(McpSession, PathBuf)>,
}

impl VokiaCliTurn {
    pub(super) fn prepare(transport: ToolTransport, call: &AgentCall) -> Result<Self, ClaudeError> {
        Ok(Self {
            session: Self::open(transport, call)?,
        })
    }

    fn open(
        transport: ToolTransport,
        call: &AgentCall,
    ) -> Result<Option<(McpSession, PathBuf)>, ClaudeError> {
        if transport != ToolTransport::VokiaCli || !call.has_mcp() {
            return Ok(None);
        }
        let Some(cli_path) = resolve_vokia_cli_path() else {
            return Ok(None);
        };
        let Some(session) = open_mcp_headless(call)? else {
            return Ok(None);
        };
        call.begin_mcp_slot(&session);
        Ok(Some((session, cli_path)))
    }

    pub(super) fn as_ref(&self) -> Option<(&McpSession, &Path)> {
        self.session
            .as_ref()
            .map(|(session, path)| (session, path.as_path()))
    }

    pub(super) fn finalize(
        self,
        result: Result<Reply, ClaudeError>,
        access: Access<'_>,
        call: &AgentCall,
    ) -> Result<Reply, ClaudeError> {
        let Some((session, _)) = self.session else {
            return result;
        };
        call.finish_mcp_slot(&session);
        let read_only = matches!(access, Access::Project(p) if p.mode == ExecutionMode::Planning);
        match result {
            Err(err) if read_only && blocked_by_sandbox(&err.to_string()) => {
                let hint = format(
                    session.locale(),
                    "adapters.vokiaCliSandboxHint",
                    &[("message", &err.to_string())],
                );
                Err(ClaudeError::Reported(hint))
            }
            other => other,
        }
    }
}

fn blocked_by_sandbox(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    SANDBOX_BLOCK_SIGNS.iter().any(|sign| lower.contains(sign))
}

#[cfg(test)]
#[path = "../../../tests/vokia_cli_locate_tests.rs"]
mod tests;
