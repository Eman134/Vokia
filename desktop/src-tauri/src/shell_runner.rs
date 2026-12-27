use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use tokio::process::Command;
use tokio::time::timeout;

use crate::claude::{base_command, kill_process_tree};
use crate::mcp::random_hex;
use crate::permissions::shell_policy::needs_shell;
use crate::silent_process::{
    classify_command, global_build_gate, share_build_quota, spawn_for_agent, CommandWeight,
};

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);
pub use crate::tool_limits::SHELL_MAX_TIMEOUT as MAX_TIMEOUT;
// Prioriza o final da saída (onde costumam estar erros e resumos de teste) mantendo o cabeçalho enxuto.
pub const OUTPUT_HEAD_BYTES: u64 = 4 * 1024;
pub const OUTPUT_TAIL_BYTES: u64 = 8 * 1024;
const CAPTURE_DIR: &str = "vokia-shell";
const CAPTURE_NAME_BYTES: usize = 8;
const PROMPT_ENV: [(&str, &str); 2] = [("GIT_TERMINAL_PROMPT", "0"), ("GH_PROMPT_DISABLED", "1")];
#[cfg(windows)]
const GIT_BASH_ENV: &str = "CLAUDE_CODE_GIT_BASH_PATH";
#[cfg(windows)]
const GIT_BASH_RELATIVE: &str = "bin/bash.exe";
#[cfg(windows)]
const GIT_INSTALL_DEPTH: usize = 3;
#[cfg(not(windows))]
const POSIX_SHELL: &str = "sh";
const SHELL_COMMAND_FLAG: &str = "-c";

#[derive(Debug)]
pub enum Ending {
    Exited(ExitStatus),
    TimedOut,
}

#[derive(Debug)]
pub struct Captured {
    pub text: String,
    pub omitted_bytes: u64,
}

#[derive(Debug)]
pub struct CommandOutcome {
    pub ending: Ending,
    pub stdout: Captured,
    pub stderr: Captured,
    pub elapsed: Duration,
}

#[derive(Debug)]
pub enum RunError {
    Capture(io::Error),
    Spawn(io::Error),
    Wait(io::Error),
    ShellMissing,
}

// A saída vai para arquivo, não para pipe: o fim do comando é a saída do processo, e um filho em segundo plano
// que herdou o descritor não segura a resposta até morrer (o que acontece quando se espera o EOF do pipe).
pub async fn run_with_env(
    dir: &Path,
    command: &str,
    limit: Duration,
    extra_env: &[(String, String)],
) -> Result<CommandOutcome, RunError> {
    let started = Instant::now();
    let weight = classify_command(command);
    // Declarado antes do ChildGuard: em cancelamento/drop, a árvore do processo morre antes de devolver a vaga.
    let _build_permit = if weight == CommandWeight::HeavyBuild {
        match timeout(limit, global_build_gate().acquire()).await {
            Ok(permit) => Some(permit),
            Err(_) => {
                return Ok(CommandOutcome {
                    ending: Ending::TimedOut,
                    stdout: Captured { text: String::new(), omitted_bytes: 0 },
                    stderr: Captured { text: String::new(), omitted_bytes: 0 },
                    elapsed: started.elapsed(),
                });
            }
        }
    } else {
        None
    };
    let capture = Capture::create().map_err(RunError::Capture)?;
    let mut child = match direct_argv(command) {
        Some(argv) => match spawn(direct_command(&argv), dir, &capture, extra_env, weight) {
            Err(RunError::Spawn(error)) if error.kind() == io::ErrorKind::NotFound => {
                spawn(shell_command(command)?, dir, &capture, extra_env, weight)?
            }
            other => other?,
        },
        None => spawn(shell_command(command)?, dir, &capture, extra_env, weight)?,
    };
    let mut guard = ChildGuard { pid: child.id() };
    let remaining = limit.saturating_sub(started.elapsed());
    let ending = match timeout(remaining, child.wait()).await {
        Ok(status) => {
            guard.disarm();
            Ending::Exited(status.map_err(RunError::Wait)?)
        }
        Err(_) => {
            guard.kill_now();
            let _ = child.wait().await;
            Ending::TimedOut
        }
    };
    Ok(CommandOutcome {
        ending,
        stdout: read_capped(&capture.stdout).map_err(RunError::Capture)?,
        stderr: read_capped(&capture.stderr).map_err(RunError::Capture)?,
        elapsed: started.elapsed(),
    })
}

fn direct_argv(command: &str) -> Option<Vec<String>> {
    if needs_shell(command) {
        return None;
    }
    shlex::split(command).filter(|argv| !argv.is_empty())
}

fn direct_command(argv: &[String]) -> Command {
    let mut command = base_command(Path::new(&argv[0]));
    command.args(&argv[1..]);
    command
}

fn shell_command(script: &str) -> Result<Command, RunError> {
    let mut command = base_command(shell_program().ok_or(RunError::ShellMissing)?);
    command.args([SHELL_COMMAND_FLAG, script]);
    Ok(command)
}

fn spawn(
    mut command: Command,
    dir: &Path,
    capture: &Capture,
    extra_env: &[(String, String)],
    weight: CommandWeight,
) -> Result<tokio::process::Child, RunError> {
    let stdout = File::options().write(true).open(&capture.stdout).map_err(RunError::Capture)?;
    let stderr = File::options().write(true).open(&capture.stderr).map_err(RunError::Capture)?;
    command
        .current_dir(dir)
        .envs(PROMPT_ENV)
        .envs(extra_env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .kill_on_drop(true);
    // Builds pesados rodam abaixo do normal para ceder CPU ao usuário; comandos leves mantêm prioridade normal.
    if weight == CommandWeight::HeavyBuild {
        spawn_for_agent(&mut command).map_err(RunError::Spawn)
    } else {
        share_build_quota(&mut command);
        command.spawn().map_err(RunError::Spawn)
    }
}

#[cfg(windows)]
pub(crate) fn shell_program() -> Option<&'static Path> {
    static GIT_BASH: OnceLock<Option<PathBuf>> = OnceLock::new();
    GIT_BASH.get_or_init(find_git_bash).as_deref()
}

#[cfg(not(windows))]
pub(crate) fn shell_program() -> Option<&'static Path> {
    static SHELL: OnceLock<Option<PathBuf>> = OnceLock::new();
    SHELL.get_or_init(|| Some(PathBuf::from(POSIX_SHELL))).as_deref()
}

// `which bash` no Windows pode achar o `System32\bash.exe` do WSL, que roda em outro sistema de arquivos.
#[cfg(windows)]
fn find_git_bash() -> Option<PathBuf> {
    if let Some(configured) = std::env::var_os(GIT_BASH_ENV).map(PathBuf::from) {
        if configured.is_file() {
            return Some(configured);
        }
    }
    let git = which::which("git").ok()?;
    git.ancestors()
        .skip(1)
        .take(GIT_INSTALL_DEPTH)
        .map(|install| install.join(GIT_BASH_RELATIVE))
        .find(|bash| bash.is_file())
}

fn read_capped(path: &Path) -> io::Result<Captured> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    if size <= OUTPUT_HEAD_BYTES + OUTPUT_TAIL_BYTES {
        let mut bytes = Vec::with_capacity(size as usize);
        file.read_to_end(&mut bytes)?;
        return Ok(Captured { text: String::from_utf8_lossy(&bytes).into_owned(), omitted_bytes: 0 });
    }
    let mut head = vec![0; OUTPUT_HEAD_BYTES as usize];
    file.read_exact(&mut head)?;
    file.seek(SeekFrom::Start(size - OUTPUT_TAIL_BYTES))?;
    let mut tail = Vec::with_capacity(OUTPUT_TAIL_BYTES as usize);
    file.read_to_end(&mut tail)?;
    Ok(Captured {
        text: format!("{}\n…\n{}", String::from_utf8_lossy(&head), String::from_utf8_lossy(&tail)),
        omitted_bytes: size - OUTPUT_HEAD_BYTES - OUTPUT_TAIL_BYTES,
    })
}

// Garante o encerramento da árvore do processo se a requisição MCP for cancelada/dropada no meio.
struct ChildGuard {
    pid: Option<u32>,
}

impl ChildGuard {
    fn disarm(&mut self) {
        self.pid = None;
    }

    fn kill_now(&mut self) {
        if let Some(pid) = self.pid.take() {
            kill_process_tree(pid);
        }
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        self.kill_now();
    }
}

struct Capture {
    stdout: PathBuf,
    stderr: PathBuf,
}

impl Capture {
    fn create() -> io::Result<Self> {
        let dir = std::env::temp_dir().join(CAPTURE_DIR);
        std::fs::create_dir_all(&dir)?;
        let name = random_hex(CAPTURE_NAME_BYTES).map_err(|error| io::Error::other(error.to_string()))?;
        let capture = Self {
            stdout: dir.join(format!("{name}.out")),
            stderr: dir.join(format!("{name}.err")),
        };
        File::create(&capture.stdout)?;
        File::create(&capture.stderr)?;
        Ok(capture)
    }
}

// O std abre arquivos com FILE_SHARE_DELETE: apagar funciona mesmo com um filho em segundo plano ainda escrevendo.
impl Drop for Capture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.stdout);
        let _ = std::fs::remove_file(&self.stderr);
    }
}
