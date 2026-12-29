use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;

use tokio::process::Command;

use crate::mcp::McpConfigFile;
use crate::permissions::ExecutionMode;
use crate::tool_limits::{AGENT_SILENCE_LIMIT, TOOL_CALL_LIMIT};

const TEXT_ONLY_MAX_TURNS: &str = "3";
const PROJECT_MAX_TURNS: &str = "120";
const CLI_TIMEOUT: Duration = Duration::from_secs(120);
// Com uma destas no ambiente a CLI cobraria por uso da API em vez de usar a assinatura. O token OAuth da
// assinatura (CLAUDE_CODE_OAUTH_TOKEN) e a rota (ANTHROPIC_BASE_URL) ficam.
const STRIPPED_AUTH_ENV: [&str; 3] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "AWS_BEARER_TOKEN_BEDROCK",
];
// Proxy corporativo não pode interceptar o loopback do servidor MCP do app.
const NO_PROXY_HOSTS: &str = "127.0.0.1,localhost";
const PERMISSION_MODE: &str = "manual";
const NO_BUILTIN_TOOLS: &str = "";
// Com a busca adiada a CLI gasta uma ida à API (ToolSearch) só para carregar o schema das ferramentas do Vokia.
const TOOL_SEARCH_ENV: &str = "ENABLE_TOOL_SEARCH";
const TOOL_SEARCH_OFF: &str = "false";
// Sem isso o cliente MCP da CLI aborta chamadas longas (como `shell` com timeoutMs > 60 s) aos 60 s padrão.
const MCP_TOOL_TIMEOUT_ENV: &str = "MCP_TOOL_TIMEOUT";
// Ignora hooks e regras do usuário (um hook que reescreve o comando faz a regra não casar).
const NO_SETTING_SOURCES: &str = "";
// Ferramentas de arquivo com padrão de caminho ficam na pasta do projeto (cwd); a regra sem padrão libera qualquer caminho, inclusive Glob e Grep.
const FILE_TOOLS: [&str; 4] = ["Edit(./**)", "Write(./**)", "Glob(./**)", "Grep(./**)"];
const EDIT_TOOLS: &str = "Read,Edit,Write,Glob,Grep";
const READ_TOOLS: &str = "Read,Glob,Grep";
const READ_ALLOWED: [&str; 2] = ["Glob(./**)", "Grep(./**)"];
struct ModeFlags {
    tools: &'static str,
    allowed: &'static [&'static [&'static str]],
}
// Nenhum nível recebe o Bash nativo: o shell é a tool `shell` do Vokia, que aplica a allowlist e o
// PermissionGate sem esperar o EOF de pipe herdado por processo em segundo plano.
// Em `Manual`, Edit/Write ficam disponíveis mas fora de `--allowedTools`, passando pelo PermissionGate.
const MANUAL_FLAGS: ModeFlags = ModeFlags {
    tools: EDIT_TOOLS,
    allowed: &[&READ_ALLOWED],
};
const EDIT_FLAGS: ModeFlags = ModeFlags {
    tools: EDIT_TOOLS,
    allowed: &[&FILE_TOOLS],
};
const READ_FLAGS: ModeFlags = ModeFlags {
    tools: READ_TOOLS,
    allowed: &[&READ_ALLOWED],
};

#[derive(Clone, Copy)]
pub enum Access<'a> {
    TextOnly,
    // Texto de terceiros: nenhuma ferramenta, porque o conteúdo pode trazer ordens para o modelo.
    Isolated,
    Project(ProjectAccess<'a>),
}

#[derive(Clone, Copy)]
pub struct ProjectAccess<'a> {
    pub dir: &'a Path,
    pub attachments: &'a Path,
    pub extra_dirs: &'a [String],
    pub mode: ExecutionMode,
    // Sem as ferramentas nativas da CLI o agente só age pelo MCP do Vokia.
    pub builtin_tools: bool,
}

const TEXT_ONLY_DIR_NAME: &str = "vokia-text-only";

impl Access<'_> {
    pub fn session_mode(&self) -> Option<ExecutionMode> {
        match self {
            Access::TextOnly | Access::Isolated => None,
            Access::Project(project) => Some(project.mode.session_mode()),
        }
    }

    // Toda CLI lê CLAUDE.md/AGENTS.md (e memória) da pasta em que roda: em modo texto, a herdada do app entraria no
    // pedido como se fosse contexto dele. Por isso uma pasta vazia e própria, nunca a do processo.
    pub fn working_dir(&self) -> &Path {
        match self {
            Access::TextOnly | Access::Isolated => text_only_dir(),
            Access::Project(project) => project.dir,
        }
    }
}

fn text_only_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(TEXT_ONLY_DIR_NAME);
        if let Err(error) = std::fs::create_dir_all(&dir) {
            crate::diagnostics::log_warn!("Não foi possível criar {}: {error}", dir.display());
            return std::env::temp_dir();
        }
        dir
    })
}

pub(crate) fn timeout_for(access: Access<'_>) -> Duration {
    match access {
        Access::TextOnly | Access::Isolated => CLI_TIMEOUT,
        Access::Project(_) => AGENT_SILENCE_LIMIT,
    }
}

pub(crate) fn agent_command(
    program: &Path,
    user_args: &[String],
    leading: &[&str],
    role: &str,
    model: &str,
    access: Access<'_>,
    mcp: Option<&McpConfigFile>,
) -> Command {
    let mut command = base_command_for_provider(program, "claude");
    command.kill_on_drop(true);
    command.env(TOOL_SEARCH_ENV, TOOL_SEARCH_OFF);
    // Argumentos do usuário e mensagem de `-p` vêm antes das opções variádicas
    // (`--tools`, `--allowedTools`), que os engoliriam; `--append-system-prompt` fica por último.
    command.current_dir(access.working_dir());
    command.args(user_args);
    command.args(leading);
    command.args([
        "--output-format",
        "stream-json",
        "--verbose",
        "--model",
        model,
    ]);
    match access {
        Access::TextOnly | Access::Isolated => {
            command
                .args(["--setting-sources", NO_SETTING_SOURCES])
                // Sem isto a CLI ainda carrega os servidores MCP pessoais do usuário.
                .arg("--strict-mcp-config")
                .args(["--tools", NO_BUILTIN_TOOLS, "--max-turns", TEXT_ONLY_MAX_TURNS]);
        }
        Access::Project(project) => {
            command
                .arg("--add-dir")
                .arg(project.dir)
                .arg(project.attachments);
            for extra_dir in project.extra_dirs {
                command.arg("--add-dir").arg(extra_dir);
            }
            command
                .args(["--permission-mode", PERMISSION_MODE])
                .args(["--setting-sources", NO_SETTING_SOURCES]);
            let tools = if project.builtin_tools {
                flags_for(project.mode).tools
            } else {
                NO_BUILTIN_TOOLS
            };
            command.args(["--tools", tools]);
            command
                .args(["--allowedTools", &allowed_with_mcp(project.mode, mcp)])
                .args(["--max-turns", PROJECT_MAX_TURNS]);
            if let Some(mcp) = mcp {
                command
                    .env(
                        MCP_TOOL_TIMEOUT_ENV,
                        TOOL_CALL_LIMIT
                            .as_millis()
                            .to_string(),
                    )
                    .arg("--mcp-config")
                    .arg(mcp.path())
                    .arg("--strict-mcp-config");
            }
        }
    }
    super::role_file::append_role(&mut command, role);
    command
}

// Os comandos variam com as fontes de configuração: a listagem usa as mesmas flags do turno.
pub(crate) fn isolated_listing_args() -> [String; 3] {
    ["--setting-sources", NO_SETTING_SOURCES, "--strict-mcp-config"].map(str::to_string)
}

fn flags_for(mode: ExecutionMode) -> &'static ModeFlags {
    match mode {
        ExecutionMode::Manual => &MANUAL_FLAGS,
        ExecutionMode::Auto | ExecutionMode::Bypass => &EDIT_FLAGS,
        ExecutionMode::Planning => &READ_FLAGS,
    }
}

fn allowed_tools(mode: ExecutionMode) -> String {
    flags_for(mode)
        .allowed
        .iter()
        .flat_map(|group| group.iter())
        .copied()
        .collect::<Vec<_>>()
        .join(",")
}

// Os nomes completos saem do registro do servidor; o curinga `mcp__vokia` não é usado.
fn allowed_with_mcp(mode: ExecutionMode, mcp: Option<&McpConfigFile>) -> String {
    let mcp_tools = mcp.map(McpConfigFile::allowed_tools).unwrap_or_default();
    std::iter::once(allowed_tools(mode))
        .chain(mcp_tools.iter().cloned())
        .collect::<Vec<_>>()
        .join(",")
}

pub(crate) fn base_command_for_provider(cli: &Path, provider_id: &str) -> Command {
    let mut command = base_command(cli);
    crate::provider_env::apply_global_provider_env(provider_id, &mut command);
    command
}

fn merged_no_proxy() -> String {
    let existing = std::env::var("NO_PROXY")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("no_proxy").ok().filter(|v| !v.trim().is_empty()))
        .unwrap_or_default();
    let trimmed = existing.trim();
    if trimmed.is_empty() {
        return NO_PROXY_HOSTS.to_string();
    }
    let mut parts: Vec<String> = trimmed
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    for host in NO_PROXY_HOSTS.split(',') {
        if !parts.iter().any(|p| p.eq_ignore_ascii_case(host)) {
            parts.push(host.to_string());
        }
    }
    parts.join(",")
}

pub(crate) fn base_command(cli: &Path) -> Command {
    let mut command = crate::silent_process::configure_tokio_command(cli);
    let no_proxy = merged_no_proxy();
    command.env("NO_PROXY", &no_proxy);
    command.env("no_proxy", &no_proxy);
    // Com stdin aberto a CLI espera 3 s por dados antes de responder.
    command.stdin(Stdio::null());
    // Só remove chaves da API Anthropic quando o binário é o Claude CLI (outros provedores podem usá-las).
    let is_claude_bin = cli
        .file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|stem| stem.to_ascii_lowercase().contains("claude"));
    if is_claude_bin {
        for name in STRIPPED_AUTH_ENV {
            command.env_remove(name);
        }
    }
    command
}

#[cfg(test)]
#[path = "../../tests/command_tests.rs"]
mod tests;
