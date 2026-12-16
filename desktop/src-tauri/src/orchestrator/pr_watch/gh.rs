use std::path::{Path, PathBuf};
use std::process::Command;

use crate::i18n::{self, Locale};

pub(super) fn run_bin(
    locale: Locale,
    dir: &Path,
    bin: &str,
    args: &[&str],
) -> Result<String, String> {
    let mut cmd = Command::new(bin);
    cmd.current_dir(dir).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::silent_process::CREATE_NO_WINDOW);
    }
    let output = cmd.output().map_err(|e| {
        i18n::format(
            locale,
            "orchestrator.prWatch.spawnFailed",
            &[("bin", bin), ("error", &e.to_string())],
        )
    })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).to_string());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let message = if stderr.is_empty() { stdout } else { stderr };
    Err(if message.is_empty() {
        i18n::format(
            locale,
            "orchestrator.prWatch.commandFailed",
            &[("bin", bin), ("args", &args.join(" "))],
        )
    } else {
        message
    })
}

pub fn check_gh_ready(locale: Locale, dir: &Path) -> (bool, bool, Option<String>) {
    if run_bin(locale, dir, "gh", &["--version"]).is_err() {
        return (
            false,
            false,
            Some(i18n::text(locale, "orchestrator.prWatch.ghMissing").to_string()),
        );
    }
    match run_bin(locale, dir, "gh", &["auth", "status"]) {
        Ok(_) => (true, true, None),
        Err(_) => (
            true,
            false,
            Some(i18n::text(locale, "orchestrator.prWatch.ghNotAuthenticated").to_string()),
        ),
    }
}

// O worktree do card, quando existe em disco; senão a pasta do projeto.
pub(super) fn work_dir(project_path: &str, worktree: Option<&str>) -> PathBuf {
    worktree
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .unwrap_or_else(|| PathBuf::from(project_path))
}
