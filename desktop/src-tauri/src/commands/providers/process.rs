use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::timeout;

use crate::claude::{
    base_command, base_command_for_provider,
    kill_process_tree,
};
use crate::i18n::{self, Locale};
use crate::provider_auth::{resolve_provider_executable, user_path};

pub(super) fn split_command(locale: Locale, command: &str) -> Result<(String, Vec<String>), String> {
    let tokens = shlex::split(command.trim())
        .ok_or_else(|| i18n::text(locale, "providers.invalidCommandQuotes").to_string())?;
    let Some((program, rest)) = tokens.split_first() else {
        return Err(i18n::text(locale, "providers.emptyCommand").to_string());
    };
    Ok((program.clone(), rest.to_vec()))
}

pub(super) fn resolve_program(locale: Locale, command: &str) -> Result<(PathBuf, Vec<String>), String> {
    let resolved = resolve_provider_executable(locale, command)?;
    Ok((resolved.program, resolved.base_args))
}

// Diretório do usuário ausente só importa a quem precisa ler o arquivo; aqui vira erro localizado.
pub(super) fn resolve_user_path(locale: Locale, raw: &str) -> Result<PathBuf, String> {
    user_path(raw).ok_or_else(|| i18n::text(locale, "providers.homeDirUndefined").to_string())
}

// Processo auxiliar com teto de tempo: estourado o limite, a árvore inteira do processo é encerrada.
pub(super) struct BoundedRun {
    locale: Locale,
    limit: Duration,
    dir: Option<PathBuf>,
}

impl BoundedRun {
    pub(super) fn new(locale: Locale, limit: Duration) -> Self {
        Self { locale, limit, dir: None }
    }

    pub(super) fn in_dir(mut self, dir: &Path) -> Self {
        self.dir = Some(dir.to_path_buf());
        self
    }

    pub(super) async fn run(&self, program: &Path, args: &[String]) -> Result<Output, String> {
        self.spawn(base_command(program), args, None).await
    }

    pub(super) async fn run_for_provider(
        &self,
        provider_id: &str,
        program: &Path,
        args: &[String],
        stdin_text: Option<&str>,
    ) -> Result<Output, String> {
        self.spawn(base_command_for_provider(program, provider_id), args, stdin_text).await
    }

    async fn spawn(&self, mut cmd: Command, args: &[String], stdin_text: Option<&str>) -> Result<Output, String> {
        cmd.kill_on_drop(true)
            .args(args)
            .stdin(if stdin_text.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(dir) = &self.dir {
            cmd.current_dir(dir);
        }
        let mut child = cmd.spawn().map_err(|error| self.failure("providers.processStartFailed", error))?;
        let pid = child.id();
        let run = async {
            if let Some(text) = stdin_text {
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(text.as_bytes()).await?;
                    let _ = stdin.shutdown().await;
                }
            }
            child.wait_with_output().await
        };
        match timeout(self.limit, run).await {
            Ok(result) => result.map_err(|error| self.failure("providers.processWaitFailed", error)),
            Err(_) => {
                if let Some(pid_num) = pid {
                    kill_process_tree(pid_num);
                }
                Err(timeout_message(self.locale, self.limit))
            }
        }
    }

    fn failure(&self, key: &str, error: std::io::Error) -> String {
        i18n::format(self.locale, key, &[("error", &error.to_string())])
    }
}

pub(super) fn timeout_message(locale: Locale, limit: Duration) -> String {
    i18n::format(locale, "providers.timeoutExceeded", &[("seconds", &limit.as_secs().to_string())])
}
