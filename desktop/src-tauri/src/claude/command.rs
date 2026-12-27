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

// Encerra o processo e seus filhos (as ferramentas que o claude lança) sem depender do drop do LiveSession.
pub fn kill_process_tree(pid: u32) {
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let mut command = std::process::Command::new("taskkill");
        command
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .creation_flags(crate::silent_process::CREATE_NO_WINDOW);
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut command = std::process::Command::new("kill");
        command.args(["-KILL", &pid.to_string()]);
        command
    };
    // Falha quando o processo já saiu, que é o resultado desejado.
    let _ = command.output();
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessChildInfo {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
}

pub const MAX_DESCENDANT_PROCESSES: usize = 24;

/// Lista processos filhos (e descendentes) ativos a partir de `root_pid` em ordem BFS.
pub fn list_descendant_processes(root_pid: u32) -> Vec<ProcessChildInfo> {
    if root_pid == 0 {
        return Vec::new();
    }
    let all = snapshot_processes();
    if all.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut queue = std::collections::VecDeque::from([root_pid]);
    let mut seen = std::collections::HashSet::from([root_pid]);
    while let Some(parent) = queue.pop_front() {
        for proc_info in &all {
            if proc_info.parent_pid == parent && seen.insert(proc_info.pid) {
                result.push(proc_info.clone());
                if result.len() >= MAX_DESCENDANT_PROCESSES {
                    return result;
                }
                queue.push_back(proc_info.pid);
            }
        }
    }
    result
}

/// Verifica se existe algum processo filho ativo descendente de `pid`.
/// Usado para não encerrar por ociosidade quando a CLI está aguardando testes ou builds longos.
pub fn has_active_child_process(pid: u32) -> bool {
    !list_descendant_processes(pid).is_empty()
}

/// Instante de criação do processo, em ms desde a época Unix.
#[cfg(windows)]
pub fn process_started_at_ms(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // FILETIME conta intervalos de 100 ns desde 1601.
    const TICKS_PER_MS: u64 = 10_000;
    const UNIX_EPOCH_MS: u64 = 11_644_473_600_000;

    let mut created = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut exited, mut kernel, mut user) = (created, created, created);
    // SAFETY: os ponteiros são de variáveis locais vivas; o handle só é usado quando não nulo e fechado uma vez.
    let read = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let read = GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user);
        CloseHandle(process);
        read
    };
    let ticks = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    (read != 0).then(|| (ticks / TICKS_PER_MS).saturating_sub(UNIX_EPOCH_MS))
}

/// Instante de criação do processo, em ms desde a época Unix (precisão de segundos do `ps`).
#[cfg(not(windows))]
pub fn process_started_at_ms(pid: u32) -> Option<u64> {
    let output = std::process::Command::new("ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let started = String::from_utf8_lossy(&output.stdout).split_whitespace().collect::<Vec<_>>().join(" ");
    let local = chrono::NaiveDateTime::parse_from_str(&started, "%a %b %d %H:%M:%S %Y").ok()?;
    let started = local.and_local_timezone(chrono::Local).earliest()?;
    u64::try_from(started.timestamp_millis()).ok()
}

/// Algum processo da máquina tem um destes nomes de executável.
#[cfg(windows)]
pub fn is_any_process_running(names: &[&str]) -> bool {
    snapshot_processes()
        .iter()
        .any(|process| names.iter().any(|name| process.name.eq_ignore_ascii_case(name)))
}

fn snapshot_processes() -> Vec<ProcessChildInfo> {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };

        // SAFETY: chamada Win32 padrão sobre snapshot de processos; `entry.dwSize` é inicializado antes do uso.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return Vec::new();
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut list = Vec::new();
            if Process32FirstW(snapshot, &mut entry) != 0 {
                loop {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                    if !name.eq_ignore_ascii_case("conhost.exe") {
                        list.push(ProcessChildInfo {
                            pid: entry.th32ProcessID,
                            parent_pid: entry.th32ParentProcessID,
                            name,
                        });
                    }
                    if Process32NextW(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snapshot);
            list
        }
    }
    #[cfg(not(windows))]
    {
        let Ok(output) = std::process::Command::new("ps")
            .args(["-eo", "pid=,ppid=,comm="])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let pid = parts.next()?.parse::<u32>().ok()?;
                let parent_pid = parts.next()?.parse::<u32>().ok()?;
                let name = parts.collect::<Vec<_>>().join(" ");
                if name.is_empty() {
                    return None;
                }
                Some(ProcessChildInfo {
                    pid,
                    parent_pid,
                    name,
                })
            })
            .collect()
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
