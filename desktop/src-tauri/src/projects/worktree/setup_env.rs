use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex as StdMutex, PoisonError};
use std::time::Duration;

use super::error::WorktreeError;
use super::super::process::{run_with_env, tail, RunError};

pub(super) static PORT_ALLOCATIONS: LazyLock<StdMutex<HashMap<PathBuf, u16>>> =
    LazyLock::new(|| StdMutex::new(HashMap::new()));
pub(super) const SETUP_TIMEOUT: Duration = Duration::from_secs(300);
pub(super) const WORKTREE_PORT_START: u16 = 4100;
pub(super) const WORKTREE_PORT_END: u16 = 4999;

#[cfg(windows)]
pub(super) const SHELL: (&str, &str) = ("cmd", "/C");
#[cfg(not(windows))]
pub(super) const SHELL: (&str, &str) = ("sh", "-c");

pub(crate) fn allocate_port(worktree_path: &Path) -> u16 {
    let mut ports = PORT_ALLOCATIONS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(&port) = ports.get(worktree_path) {
        return port;
    }
    let used: HashSet<u16> = ports.values().copied().collect();
    let chosen = (WORKTREE_PORT_START..=WORKTREE_PORT_END)
        .find(|port| !used.contains(port) && std::net::TcpListener::bind(("127.0.0.1", *port)).is_ok())
        .unwrap_or_else(|| {
            (WORKTREE_PORT_START..=u16::MAX)
                .find(|port| !used.contains(port))
                .unwrap_or(WORKTREE_PORT_START)
        });
    ports.insert(worktree_path.to_path_buf(), chosen);
    chosen
}

pub(super) fn release_port(worktree_path: &Path) {
    let mut ports = PORT_ALLOCATIONS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    ports.remove(worktree_path);
}

#[derive(Clone, Debug, Default)]
pub struct WorktreeAccelerate {
    pub copy_paths: Option<String>,
    pub cache_node: bool,
    pub cache_rust: bool,
}

pub(crate) fn cargo_target_env(project_dir: &Path, cache_rust: bool) -> Option<(String, String)> {
    if !cache_rust {
        return None;
    }
    let dir = project_dir.join(".vokia-cargo-target");
    Some((
        "CARGO_TARGET_DIR".to_string(),
        dir.to_string_lossy().into_owned(),
    ))
}

// Compartilha o target do Cargo entre worktrees e habilita `sccache` quando disponível no PATH.
pub(crate) fn cargo_cache_envs(project_dir: &Path, cache_rust: bool) -> Vec<(String, String)> {
    let mut envs = Vec::new();
    if let Some(target_env) = cargo_target_env(project_dir, cache_rust) {
        envs.push(target_env);
        if std::env::var_os("RUSTC_WRAPPER").is_none() && has_sccache() {
            envs.push(("RUSTC_WRAPPER".to_string(), "sccache".to_string()));
        }
    }
    envs
}

fn has_sccache() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let Some(path_var) = std::env::var_os("PATH") else {
            return false;
        };
        #[cfg(windows)]
        let bin = "sccache.exe";
        #[cfg(not(windows))]
        let bin = "sccache";
        std::env::split_paths(&path_var).any(|dir| dir.join(bin).is_file())
    })
}

pub(crate) fn worktree_env(
    project_dir: &Path,
    worktree_path: &Path,
    item_id: &str,
) -> Vec<(String, String)> {
    worktree_env_with_options(project_dir, worktree_path, item_id, false)
}

pub(crate) fn worktree_env_with_options(
    project_dir: &Path,
    worktree_path: &Path,
    item_id: &str,
    cache_rust: bool,
) -> Vec<(String, String)> {
    let port = allocate_port(worktree_path);
    let mut envs = vec![
        (
            "VOKIA_WORKTREE_PATH".to_string(),
            worktree_path.to_string_lossy().into_owned(),
        ),
        (
            "VOKIA_PROJECT_ROOT".to_string(),
            project_dir.to_string_lossy().into_owned(),
        ),
        ("VOKIA_CARD_ID".to_string(), item_id.to_string()),
        ("VOKIA_PORT".to_string(), port.to_string()),
    ];
    envs.extend(cargo_cache_envs(project_dir, cache_rust));
    envs
}

pub(super) async fn run_setup(
    path: &Path,
    command: &str,
    envs: &[(String, String)],
) -> Result<(), WorktreeError> {
    let output = run_with_env(
        Path::new(SHELL.0),
        &[SHELL.1, command],
        Some(path),
        Some(SETUP_TIMEOUT),
        envs,
    )
    .await
    .map_err(|error| match error {
        RunError::TimedOut => WorktreeError::SetupTimedOut(path.to_path_buf()),
        RunError::Spawn(error) => WorktreeError::SetupFailed {
            path: path.to_path_buf(),
            output: error.to_string(),
        },
    })?;
    if output.status.success() {
        return Ok(());
    }
    Err(WorktreeError::SetupFailed {
        path: path.to_path_buf(),
        output: tail(&output),
    })
}

pub(super) async fn run_teardown(path: &Path, command: &str, envs: &[(String, String)]) -> Option<String> {
    let output = match run_with_env(
        Path::new(SHELL.0),
        &[SHELL.1, command],
        Some(path),
        Some(SETUP_TIMEOUT),
        envs,
    )
    .await
    {
        Ok(output) => output,
        Err(RunError::TimedOut) => {
            return Some(format!(
                "Encerramento do worktree passou de {} s em {}.",
                SETUP_TIMEOUT.as_secs(),
                path.display()
            ));
        }
        Err(RunError::Spawn(error)) => {
            return Some(format!(
                "Falha ao executar encerramento do worktree em {}: {error}",
                path.display()
            ));
        }
    };
    if output.status.success() {
        return None;
    }
    Some(format!(
        "Encerramento do worktree falhou em {}:\n{}",
        path.display(),
        tail(&output)
    ))
}
