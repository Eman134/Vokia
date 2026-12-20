use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::process::Output;
use std::time::Duration;

use tokio::process::Command;
use tokio::time::timeout;

use crate::claude::base_command;
use crate::i18n::{self, Locale};

// Sem teto, um pull/push que espera credencial ou editor deixa a página girando para sempre.
const GIT_COMMAND_TIMEOUT: Duration = Duration::from_secs(120);

static GIT_BINARY: OnceLock<PathBuf> = OnceLock::new();

pub(super) struct GitRepo {
    git: PathBuf,
    root: String,
    locale: Locale,
}

impl GitRepo {
    pub(super) fn locate(root: &Path, locale: Locale) -> Option<Self> {
        let git = git_binary()?;
        Some(Self { git, root: root.to_string_lossy().into_owned(), locale })
    }

    pub(super) fn locale(&self) -> Locale {
        self.locale
    }

    // Leituras (status, diff, log) não regravam o índice: sem isso cada consulta reescreve o índice e disputa o lock com as demais.
    // Sem tty o git não consegue perguntar nada: falha na hora em vez de esperar. O helper de credenciais (GUI) segue funcionando.
    pub(super) fn command(&self, args: &[&str]) -> Command {
        let mut command = base_command(&self.git);
        command.args(["-C", &self.root]).args(args).env("GIT_TERMINAL_PROMPT", "0").env("GIT_OPTIONAL_LOCKS", "0").kill_on_drop(true);
        command
    }

    pub(super) async fn output(&self, args: &[&str]) -> Result<Output, String> {
        timeout(GIT_COMMAND_TIMEOUT, self.command(args).output())
            .await
            .map_err(|_| self.timed_out(args.first().copied().unwrap_or_default()))?
            .map_err(|error| error.to_string())
    }

    pub(super) fn timed_out(&self, command: &str) -> String {
        i18n::format(self.locale, "commands.workspaceTree.gitCommandTimedOut", &[("command", command)])
    }

    pub(super) async fn primary_remote(&self) -> Option<String> {
        self.stdout(&["remote"]).await.and_then(|text| text.lines().next().map(|line| line.trim().to_string())).filter(|remote| !remote.is_empty())
    }

    pub(super) async fn has_upstream(&self) -> bool {
        self.trimmed(&["rev-parse", "--abbrev-ref", "@{upstream}"]).await.is_some()
    }

    pub(super) async fn stdout(&self, args: &[&str]) -> Option<String> {
        let out = self.output(args).await.ok().filter(|out| out.status.success())?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub(super) async fn trimmed(&self, args: &[&str]) -> Option<String> {
        self.stdout(args).await.map(|text| text.trim().to_string()).filter(|text| !text.is_empty())
    }

    pub(super) async fn run_checked(&self, args: &[&str]) -> Result<Output, String> {
        let out = self.output(args).await?;
        if out.status.success() {
            return Ok(out);
        }
        Err(self.failure_message(&out, args.first().copied().unwrap_or_default()))
    }

    fn failure_message(&self, out: &Output, command: &str) -> String {
        [&out.stderr, &out.stdout]
            .into_iter()
            .map(|bytes| trimmed_text(bytes))
            .find(|text| !text.is_empty())
            .unwrap_or_else(|| {
                i18n::format(self.locale, "commands.workspaceTree.gitCommandFailed", &[("command", command)])
            })
    }
}

// A busca no PATH custa um processo-inteiro de syscalls no Windows e rodava a cada comando; só o sucesso é guardado.
fn git_binary() -> Option<PathBuf> {
    if let Some(found) = GIT_BINARY.get() {
        return Some(found.clone());
    }
    let found = which::which("git").ok()?;
    Some(GIT_BINARY.get_or_init(|| found).clone())
}

pub(super) fn trimmed_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}
