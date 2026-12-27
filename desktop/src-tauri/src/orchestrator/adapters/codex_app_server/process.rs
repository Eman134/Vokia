use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use crate::claude::{base_command_for_provider, kill_process_tree};
use crate::mcp::McpSession;
use crate::orchestrator::session_pool::NO_PID;

use super::rpc::{INITIAL_HANDSHAKE_TIMEOUT, RPC_REQUEST_TIMEOUT};
use super::sessions::{SERVER_IDLE_SHUTDOWN_TIMEOUT, THREAD_IDLE_UNSUBSCRIBE_TIMEOUT};

pub(super) const FEATURE_TOOL_SUGGEST: &str = "features.tool_suggest";
pub(super) const FEATURE_RECOMMENDED_PLUGINS: &str = "features.recommended_plugins";
pub(super) const MCP_TOKEN_ENV: &str = "VOKIA_MCP_TOKEN";
#[cfg(not(windows))]
pub(super) const UNIX_SIGTERM_GRACE_MS: u64 = 500;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ServerKey {
    pub program: PathBuf,
    pub user_args: Vec<String>,
}

impl ServerKey {
    pub fn new(program: &Path, user_args: &[String]) -> Self {
        Self {
            program: program.to_path_buf(),
            user_args: user_args.to_vec(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CodexIdleConfig {
    pub thread_idle_timeout: Duration,
    pub server_idle_timeout: Duration,
    pub handshake_timeout: Duration,
    pub rpc_timeout: Duration,
}

impl Default for CodexIdleConfig {
    fn default() -> Self {
        Self {
            thread_idle_timeout: THREAD_IDLE_UNSUBSCRIBE_TIMEOUT,
            server_idle_timeout: SERVER_IDLE_SHUTDOWN_TIMEOUT,
            handshake_timeout: INITIAL_HANDSHAKE_TIMEOUT,
            rpc_timeout: RPC_REQUEST_TIMEOUT,
        }
    }
}

// ==========================================
// 1. Flags de economia de tokens e comando
// ==========================================

pub fn has_user_config_override(user_args: &[String], key: &str) -> bool {
    let mut i = 0;
    while i < user_args.len() {
        let arg = user_args[i].as_str();
        let candidate = if arg == "-c" || arg == "--config" {
            i += 1;
            user_args.get(i).map(String::as_str)
        } else if let Some(rest) = arg.strip_prefix("--config=") {
            Some(rest)
        } else if let Some(rest) = arg.strip_prefix("-c") {
            Some(rest).filter(|rest| !rest.is_empty())
        } else {
            None
        };

        if let Some(raw) = candidate {
            let lhs = raw
                .split_once('=')
                .map(|(k, _)| k)
                .unwrap_or(raw)
                .trim()
                .trim_matches(['"', '\'']);
            if lhs.eq_ignore_ascii_case(key) {
                return true;
            }
        }
        i += 1;
    }
    false
}

pub fn token_saving_config_args(user_args: &[String]) -> Vec<String> {
    let mut extra = Vec::new();
    if !has_user_config_override(user_args, FEATURE_TOOL_SUGGEST) {
        extra.push("-c".to_string());
        extra.push(format!("{FEATURE_TOOL_SUGGEST}=false"));
    }
    if !has_user_config_override(user_args, FEATURE_RECOMMENDED_PLUGINS) {
        extra.push("-c".to_string());
        extra.push(format!("{FEATURE_RECOMMENDED_PLUGINS}=false"));
    }
    extra
}

pub fn build_app_server_command(
    program: &Path,
    user_args: &[String],
    mcp: Option<&McpSession>,
) -> Command {
    let mut command = base_command_for_provider(program, "codex");
    command.kill_on_drop(true);
    command.args(user_args);
    command.args(token_saving_config_args(user_args));
    if let Some(session) = mcp {
        command.env(MCP_TOKEN_ENV, session.token());
        command.args([
            "-c",
            &format!("mcp_servers.vokia.url=\"{}\"", session.url()),
        ]);
        command.args([
            "-c",
            &format!("mcp_servers.vokia.bearer_token_env_var=\"{MCP_TOKEN_ENV}\""),
        ]);
        command.args([
            "-c",
            &format!(
                "mcp_servers.vokia.tool_timeout_sec={}",
                crate::shell_runner::MCP_CLIENT_TOOL_TIMEOUT.as_secs()
            ),
        ]);
    }
    command.arg("app-server");
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(unix)]
    {
        // Coloca o codex app-server em seu próprio process group para encerrar toda a árvore com SIGTERM -> SIGKILL.
        command.process_group(0);
    }

    command
}

/// Encerra a árvore de processos do `codex app-server`:
/// - Windows: `taskkill /PID <pid> /T /F` (sem janela de console).
/// - Unix: `SIGTERM` no process group (`-<pid>`), breve espera e `SIGKILL` no process group.
pub fn terminate_process_tree(pid: u32) {
    if pid == NO_PID {
        return;
    }
    #[cfg(windows)]
    {
        kill_process_tree(pid);
    }
    #[cfg(not(windows))]
    {
        let pgid = format!("-{pid}");
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &pgid])
            .output();
        std::thread::sleep(Duration::from_millis(UNIX_SIGTERM_GRACE_MS));
        let _ = std::process::Command::new("kill")
            .args(["-KILL", &pgid])
            .output();
        kill_process_tree(pid);
    }
}
