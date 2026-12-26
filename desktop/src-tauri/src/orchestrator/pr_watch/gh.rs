use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::i18n::{self, Locale};

const GH_COMMAND_TIMEOUT: Duration = Duration::from_secs(25);
const POLL_INTERVAL: Duration = Duration::from_millis(50);

pub(super) fn run_bin(
    locale: Locale,
    dir: &Path,
    bin: &str,
    args: &[&str],
) -> Result<String, String> {
    let mut cmd = Command::new(bin);
    cmd.current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::silent_process::CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| {
        i18n::format(
            locale,
            "orchestrator.prWatch.spawnFailed",
            &[("bin", bin), ("error", &e.to_string())],
        )
    })?;
    let stdout_handle = child.stdout.take().map(|mut out| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = out.read_to_end(&mut buf);
            buf
        })
    });
    let stderr_handle = child.stderr.take().map(|mut err| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = err.read_to_end(&mut buf);
            buf
        })
    });
    let deadline = Instant::now() + GH_COMMAND_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(i18n::format(
                        locale,
                        "orchestrator.prWatch.commandFailed",
                        &[("bin", bin), ("args", &args.join(" "))],
                    ));
                }
                std::thread::sleep(POLL_INTERVAL);
            }
            Err(e) => {
                let _ = child.kill();
                return Err(i18n::format(
                    locale,
                    "orchestrator.prWatch.spawnFailed",
                    &[("bin", bin), ("error", &e.to_string())],
                ));
            }
        }
    };
    let stdout_bytes = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr_bytes = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    if status.success() {
        return Ok(String::from_utf8_lossy(&stdout_bytes).to_string());
    }
    let stderr = String::from_utf8_lossy(&stderr_bytes).trim().to_string();
    let stdout = String::from_utf8_lossy(&stdout_bytes).trim().to_string();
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
