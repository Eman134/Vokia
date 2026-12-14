use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex as StdMutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::sync::Mutex as AsyncMutex;

use crate::i18n::{self, Locale};

use super::process::{run, run_with_env, tail, RunError, GIT_MISSING_MESSAGE, GIT_PROGRAM};

// Uma trava por pasta de card: réplicas do mesmo card esperam uma só criação; cards diferentes não se bloqueiam.
static ITEM_LOCKS: LazyLock<StdMutex<HashMap<PathBuf, Arc<AsyncMutex<()>>>>> =
    LazyLock::new(|| StdMutex::new(HashMap::new()));
static PORT_ALLOCATIONS: LazyLock<StdMutex<HashMap<PathBuf, u16>>> =
    LazyLock::new(|| StdMutex::new(HashMap::new()));

const TEMP_DIR: &str = "temp";
const WORKTREES_DIR: &str = "worktrees";
pub(crate) const BRANCH_PREFIX: &str = "vokia/";
const SETUP_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_PATH_CHARS: usize = 260;
const WORKTREE_PORT_START: u16 = 4100;
const WORKTREE_PORT_END: u16 = 4999;
const FETCH_TIMEOUT: Duration = Duration::from_secs(120);
const DEFAULT_REMOTE: &str = "origin";
const REMOTES_REF_PREFIX: &str = "refs/remotes/";
// Mesmo formato do Orca: um caminho literal ignorado pelo git por linha, copiado do checkout principal.
pub(crate) const WORKTREE_INCLUDE_FILE: &str = ".worktreeinclude";
const INCLUDE_PATTERN_CHARS: [char; 3] = ['*', '?', '['];
static NEXT_PATCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(windows)]
const SHELL: (&str, &str) = ("cmd", "/C");
#[cfg(not(windows))]
const SHELL: (&str, &str) = ("sh", "-c");

#[derive(Debug)]
pub enum WorktreeError {
    GitNotInstalled(String),
    NoBaseBranch,
    NameConflict(String),
    PathTooLong(String),
    Git(String),
    Io(String),
    SetupFailed { path: PathBuf, output: String },
    SetupTimedOut(PathBuf),
    UncommittedChanges(PathBuf),
    InvalidBranch(String),
    BranchExists(String),
    BranchNotFound(String),
    RefNotFound(String),
    CopyFailed(String),
}

impl WorktreeError {
    /// Formata o erro no idioma especificado.
    #[allow(dead_code)]
    pub fn localized(&self, locale: Locale) -> String {
        if locale == Locale::PtBr {
            return self.to_string();
        }
        match self {
            WorktreeError::GitNotInstalled(message) => {
                if message == GIT_MISSING_MESSAGE {
                    "Git is not installed or not in PATH.".to_string()
                } else if let Some(rest) = message.strip_prefix("Não foi possível executar o git: ")
                {
                    format!("Could not run git: {rest}")
                } else {
                    message.clone()
                }
            }
            WorktreeError::NoBaseBranch => {
                "The project is not on a branch; worktrees require a base branch.".to_string()
            }
            WorktreeError::NameConflict(name) => format!(
                "Another item already uses the name {name} for branch and folder; nothing was created."
            ),
            WorktreeError::PathTooLong(path) => {
                format!("The path {path} exceeds {MAX_PATH_CHARS} characters.")
            }
            WorktreeError::Git(output) => {
                if output == "O git não respondeu." {
                    "Git did not respond.".to_string()
                } else if let Some(rest) = output.strip_prefix("contagem de commits inválida: ") {
                    format!("Git rejected the command:\ninvalid commit count: {rest}")
                } else {
                    format!("Git rejected the command:\n{output}")
                }
            }
            WorktreeError::Io(message) => {
                format!("Could not create the worktrees folder: {message}")
            }
            WorktreeError::SetupFailed { path, output } => format!(
                "The setup command failed in {}; the worktree was kept.\n{output}",
                path.display()
            ),
            WorktreeError::SetupTimedOut(path) => format!(
                "The setup command exceeded {} s in {}; the worktree was kept.",
                SETUP_TIMEOUT.as_secs(),
                path.display()
            ),
            WorktreeError::UncommittedChanges(path) => format!(
                "{} has uncommitted changes; the worktree was kept.",
                path.display()
            ),
            WorktreeError::InvalidBranch(_)
            | WorktreeError::BranchExists(_)
            | WorktreeError::BranchNotFound(_)
            | WorktreeError::RefNotFound(_)
            | WorktreeError::CopyFailed(_) => self.catalog_message(locale).unwrap_or_default(),
        }
    }

    fn catalog_message(&self, locale: Locale) -> Option<String> {
        let (key, var, value) = match self {
            WorktreeError::InvalidBranch(name) => ("invalidBranch", "branch", name),
            WorktreeError::BranchExists(name) => ("branchExists", "branch", name),
            WorktreeError::BranchNotFound(name) => ("branchNotFound", "branch", name),
            WorktreeError::RefNotFound(name) => ("refNotFound", "ref", name),
            WorktreeError::CopyFailed(detail) => ("copyFailed", "detail", detail),
            _ => return None,
        };
        Some(i18n::format(
            locale,
            &format!("cardWorkspace.errors.{key}"),
            &[(var, value.as_str())],
        ))
    }
}

impl fmt::Display for WorktreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WorktreeError::GitNotInstalled(message) => f.write_str(message),
            WorktreeError::NoBaseBranch => {
                f.write_str("O projeto não está numa branch; o worktree precisa de uma branch base.")
            }
            WorktreeError::NameConflict(name) => write!(
                f,
                "Outro item já usa o nome {name} para branch e pasta; nada foi criado."
            ),
            WorktreeError::PathTooLong(path) => {
                write!(f, "O caminho {path} passa de {MAX_PATH_CHARS} caracteres.")
            }
            WorktreeError::Git(output) => write!(f, "O git recusou o comando:\n{output}"),
            WorktreeError::Io(message) => {
                write!(f, "Não foi possível criar a pasta dos worktrees: {message}")
            }
            WorktreeError::SetupFailed { path, output } => write!(
                f,
                "O comando de preparo falhou em {}; o worktree foi mantido.\n{output}",
                path.display()
            ),
            WorktreeError::SetupTimedOut(path) => write!(
                f,
                "O comando de preparo passou de {} s em {}; o worktree foi mantido.",
                SETUP_TIMEOUT.as_secs(),
                path.display()
            ),
            WorktreeError::UncommittedChanges(path) => write!(
                f,
                "{} tem alterações não commitadas; o worktree foi mantido.",
                path.display()
            ),
            other => f.write_str(&other.catalog_message(Locale::PtBr).unwrap_or_default()),
        }
    }
}

pub struct Worktree {
    #[cfg_attr(not(test), allow(dead_code))] // lido só nos testes
    pub branch: String,
    pub path: PathBuf,
}


pub enum RemoveOutcome {
    Removed,
    BranchKept { commits: u32 },
}

// Id com caractere fora de [A-Za-z0-9._-] vira "-" para caber em nome de branch e de pasta.
fn safe_name(item_id: &str) -> String {
    item_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect()
}

fn find_git() -> Result<PathBuf, WorktreeError> {
    which::which(GIT_PROGRAM)
        .map_err(|_| WorktreeError::GitNotInstalled(GIT_MISSING_MESSAGE.to_string()))
}

pub async fn is_git_repo(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let Ok(git_path) = find_git() else {
        return false;
    };
    matches!(
        git(&git_path, dir, &["rev-parse", "--is-inside-work-tree"]).await,
        Ok(output) if output == "true"
    )
}

// Repositório recém-criado tem branch atual mas nenhum commit: `worktree add` recusa com "invalid reference".
pub async fn can_branch(dir: &Path) -> bool {
    if !is_git_repo(dir).await {
        return false;
    }
    let Ok(git_path) = find_git() else {
        return false;
    };
    git(&git_path, dir, &["rev-parse", "--verify", "--quiet", "HEAD"])
        .await
        .is_ok()
}

fn spawn_error(error: RunError) -> WorktreeError {
    match error {
        RunError::Spawn(error) => {
            WorktreeError::GitNotInstalled(format!("Não foi possível executar o git: {error}"))
        }
        RunError::TimedOut => WorktreeError::Git("O git não respondeu.".to_string()),
    }
}

async fn git(git: &Path, dir: &Path, args: &[&str]) -> Result<String, WorktreeError> {
    let output = run(git, args, Some(dir), None).await.map_err(spawn_error)?;
    if !output.status.success() {
        return Err(WorktreeError::Git(tail(&output)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

async fn branch_exists(git_path: &Path, dir: &Path, branch: &str) -> Result<bool, WorktreeError> {
    let reference = format!("refs/heads/{branch}");
    let output = run(
        git_path,
        &["rev-parse", "--verify", "--quiet", &reference],
        Some(dir),
        None,
    )
    .await
    .map_err(spawn_error)?;
    Ok(output.status.success())
}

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

fn release_port(worktree_path: &Path) {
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
    if let Some(target_env) = cargo_target_env(project_dir, cache_rust) {
        envs.push(target_env);
    }
    envs
}

async fn run_setup(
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

async fn run_teardown(path: &Path, command: &str, envs: &[(String, String)]) -> Option<String> {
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

// Pasta onde ficam os worktrees de um projeto; o agente trabalha e lista dentro dela.
pub(crate) fn project_worktrees_dir(data_dir: &Path, project_id: i64) -> PathBuf {
    data_dir.join(TEMP_DIR).join(WORKTREES_DIR).join(project_id.to_string())
}

pub(crate) fn worktree_path_for(worktrees_root: &Path, item_id: &str) -> PathBuf {
    worktrees_root.join(safe_name(item_id))
}

// Onde o worktree nasce e com que branch. O padrão é o de sempre: branch vokia/<card> a partir da branch atual.
#[derive(Default)]
pub struct WorktreeRequest {
    pub branch: Option<String>,
    pub base_ref: Option<String>,
    pub pull_request: Option<u64>,
    pub existing_branch: bool,
    pub copy_from: Option<CopySource>,
}

pub struct CopySource {
    pub path: PathBuf,
    pub include_changes: bool,
}

pub async fn create(
    project_dir: &Path,
    worktrees_root: &Path,
    item_id: &str,
    setup_command: Option<&str>,
) -> Result<Worktree, WorktreeError> {
    create_with(
        project_dir,
        worktrees_root,
        item_id,
        &WorktreeRequest::default(),
        setup_command,
    )
    .await
}

pub async fn create_with(
    project_dir: &Path,
    worktrees_root: &Path,
    item_id: &str,
    request: &WorktreeRequest,
    setup_command: Option<&str>,
) -> Result<Worktree, WorktreeError> {
    create_with_options(
        project_dir,
        worktrees_root,
        item_id,
        request,
        setup_command,
        &WorktreeAccelerate::default(),
    )
    .await
}

pub async fn create_with_options(
    project_dir: &Path,
    worktrees_root: &Path,
    item_id: &str,
    request: &WorktreeRequest,
    setup_command: Option<&str>,
    accelerate: &WorktreeAccelerate,
) -> Result<Worktree, WorktreeError> {
    let git_path = find_git()?;
    let name = safe_name(item_id);
    let path = worktrees_root.join(&name);
    if path.as_os_str().len() > MAX_PATH_CHARS {
        return Err(WorktreeError::PathTooLong(path.display().to_string()));
    }
    let custom_branch = request
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|branch| !branch.is_empty());
    if let Some(branch) = custom_branch {
        validate_branch_name(&git_path, project_dir, branch).await?;
    }
    let default_branch = format!("{BRANCH_PREFIX}{name}");
    if path.exists()
        || (custom_branch.is_none() && branch_exists(&git_path, project_dir, &default_branch).await?)
    {
        return Err(WorktreeError::NameConflict(name));
    }
    let checkout = if request.existing_branch {
        let branch = custom_branch.ok_or_else(|| WorktreeError::BranchNotFound(String::new()))?;
        existing_checkout(&git_path, project_dir, branch).await?
    } else {
        let branch = custom_branch.map_or(default_branch, str::to_string);
        if custom_branch.is_some() && branch_exists(&git_path, project_dir, &branch).await? {
            return Err(WorktreeError::BranchExists(branch));
        }
        let start = resolve_start(&git_path, project_dir, request).await?;
        Checkout {
            branch,
            created: true,
            start: Some(start),
        }
    };
    std::fs::create_dir_all(worktrees_root).map_err(|error| WorktreeError::Io(error.to_string()))?;
    let path_arg = path.to_string_lossy().into_owned();
    let mut args = vec!["worktree", "add"];
    match (&checkout.start, checkout.created) {
        (Some(start), true) => args.extend(["-b", &checkout.branch, &path_arg, start]),
        (Some(remote), false) => args.extend(["--track", "-b", &checkout.branch, &path_arg, remote]),
        (None, _) => args.extend([path_arg.as_str(), &checkout.branch]),
    }
    git(&git_path, project_dir, &args).await?;
    // Branch criada pelo --track também é nossa: desfazer o worktree a apaga junto.
    let owns_branch = checkout.created || checkout.start.is_some();
    let envs = worktree_env_with_options(project_dir, &path, item_id, accelerate.cache_rust);
    // A pasta que fica depois de um preparo falho seria reaproveitada pelo ensure como se estivesse pronta.
    if let Err(error) = prepare(&git_path, project_dir, &path, request, setup_command, accelerate, &envs).await {
        release_port(&path);
        let mut rollback_steps: Vec<Vec<&str>> =
            vec![vec!["worktree", "remove", "--force", &path_arg]];
        if owns_branch {
            rollback_steps.push(vec!["branch", "-D", &checkout.branch]);
        }
        for args in rollback_steps {
            if let Err(rollback) = git(&git_path, project_dir, &args).await {
                eprintln!("Não foi possível desfazer o worktree de {item_id} após o preparo falhar: {rollback}");
            }
        }
        return Err(error);
    }
    Ok(Worktree {
        branch: checkout.branch,
        path,
    })
}

// start None: a branch local já existe e só é checada. start Some sem created: branch remota rastreada.
struct Checkout {
    branch: String,
    created: bool,
    start: Option<String>,
}

async fn existing_checkout(
    git_path: &Path,
    project_dir: &Path,
    branch: &str,
) -> Result<Checkout, WorktreeError> {
    if branch_exists(git_path, project_dir, branch).await? {
        return Ok(Checkout {
            branch: branch.to_string(),
            created: false,
            start: None,
        });
    }
    refresh_remote_ref(git_path, project_dir, branch).await;
    let remote_ref = format!("{REMOTES_REF_PREFIX}{branch}");
    let tracked = run(
        git_path,
        &["rev-parse", "--verify", "--quiet", &remote_ref],
        Some(project_dir),
        None,
    )
    .await
    .map_err(spawn_error)?;
    let local = branch.split_once('/').map(|(_, local)| local);
    match local {
        Some(local) if tracked.status.success() && !local.is_empty() => {
            if branch_exists(git_path, project_dir, local).await? {
                return Err(WorktreeError::BranchExists(local.to_string()));
            }
            Ok(Checkout {
                branch: local.to_string(),
                created: false,
                start: Some(branch.to_string()),
            })
        }
        _ => Err(WorktreeError::BranchNotFound(branch.to_string())),
    }
}

async fn validate_branch_name(
    git_path: &Path,
    project_dir: &Path,
    branch: &str,
) -> Result<(), WorktreeError> {
    let output = run(
        git_path,
        &["check-ref-format", "--branch", branch],
        Some(project_dir),
        None,
    )
    .await
    .map_err(spawn_error)?;
    if output.status.success() && !branch.starts_with('-') {
        Ok(())
    } else {
        Err(WorktreeError::InvalidBranch(branch.to_string()))
    }
}

// Ordem de prioridade: PR, ref escolhida, HEAD da cópia de origem, branch atual do projeto.
async fn resolve_start(
    git_path: &Path,
    project_dir: &Path,
    request: &WorktreeRequest,
) -> Result<String, WorktreeError> {
    if let Some(number) = request.pull_request {
        let refspec = format!("pull/{number}/head");
        fetch(git_path, project_dir, &[DEFAULT_REMOTE, &refspec]).await?;
        return git(git_path, project_dir, &["rev-parse", "FETCH_HEAD"]).await;
    }
    let base_ref = request
        .base_ref
        .as_deref()
        .map(str::trim)
        .filter(|base| !base.is_empty());
    if let Some(base) = base_ref {
        if base.starts_with('-') {
            return Err(WorktreeError::RefNotFound(base.to_string()));
        }
        refresh_remote_ref(git_path, project_dir, base).await;
        let commit = format!("{base}^{{commit}}");
        let output = run(
            git_path,
            &["rev-parse", "--verify", "--quiet", &commit],
            Some(project_dir),
            None,
        )
        .await
        .map_err(spawn_error)?;
        if !output.status.success() {
            return Err(WorktreeError::RefNotFound(base.to_string()));
        }
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }
    if let Some(source) = &request.copy_from {
        return git(git_path, &source.path, &["rev-parse", "HEAD"]).await;
    }
    let base = git(git_path, project_dir, &["branch", "--show-current"]).await?;
    if base.is_empty() {
        return Err(WorktreeError::NoBaseBranch);
    }
    Ok(base)
}

async fn fetch(git_path: &Path, project_dir: &Path, args: &[&str]) -> Result<(), WorktreeError> {
    let mut full = vec!["fetch", "--quiet"];
    full.extend_from_slice(args);
    let output = run(git_path, &full, Some(project_dir), Some(FETCH_TIMEOUT))
        .await
        .map_err(spawn_error)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(WorktreeError::Git(tail(&output)))
    }
}

// Ref remota (origin/x) é atualizada antes de virar base; sem rede, segue com a cópia local que já existe.
async fn refresh_remote_ref(git_path: &Path, project_dir: &Path, reference: &str) {
    let Ok(full) = git(
        git_path,
        project_dir,
        &["rev-parse", "--symbolic-full-name", reference],
    )
    .await
    else {
        return;
    };
    let Some((remote, branch)) = full
        .strip_prefix(REMOTES_REF_PREFIX)
        .and_then(|rest| rest.split_once('/'))
    else {
        return;
    };
    if let Err(error) = fetch(git_path, project_dir, &[remote, branch]).await {
        eprintln!("Não foi possível atualizar {reference}; usando a cópia local: {error}");
    }
}

async fn prepare(
    git_path: &Path,
    project_dir: &Path,
    path: &Path,
    request: &WorktreeRequest,
    setup_command: Option<&str>,
    accelerate: &WorktreeAccelerate,
    envs: &[(String, String)],
) -> Result<(), WorktreeError> {
    let started = std::time::Instant::now();
    let extra_paths = parse_copy_paths(accelerate.copy_paths.as_deref());
    copy_included_with_extra(project_dir, path, &extra_paths)?;
    if let Some(source) = request.copy_from.as_ref().filter(|source| source.include_changes) {
        carry_changes(git_path, &source.path, path).await?;
    }
    let node_cached = if accelerate.cache_node {
        try_link_node_modules(project_dir, path)
    } else {
        false
    };
    if node_cached {
        eprintln!(
            "Worktree {} reutilizou node_modules por lockfile idêntico ({} ms).",
            path.display(),
            started.elapsed().as_millis()
        );
    } else if let Some(command) = setup_command.map(str::trim).filter(|text| !text.is_empty()) {
        run_setup(path, command, envs).await?;
    }
    eprintln!(
        "Worktree {} preparado em {} ms (cache_node={}, cache_rust={}).",
        path.display(),
        started.elapsed().as_millis(),
        node_cached,
        accelerate.cache_rust
    );
    Ok(())
}

pub(crate) fn parse_copy_paths(raw: Option<&str>) -> Vec<PathBuf> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    raw.split([',', '\n', ';'])
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with('!'))
        .filter(|line| !line.contains(INCLUDE_PATTERN_CHARS))
        .map(|line| PathBuf::from(line.trim_start_matches("./")))
        .filter(|path| {
            !path.as_os_str().is_empty()
                && path
                    .components()
                    .all(|component| matches!(component, std::path::Component::Normal(_)))
        })
        .collect()
}

pub(crate) fn try_link_node_modules(project_dir: &Path, worktree_path: &Path) -> bool {
    let source_modules = project_dir.join("node_modules");
    let target_modules = worktree_path.join("node_modules");
    if !source_modules.is_dir() || target_modules.exists() {
        return false;
    }
    const LOCKFILES: [&str; 3] = ["package-lock.json", "pnpm-lock.yaml", "yarn.lock"];
    let mut matched = false;
    for lockfile in LOCKFILES {
        let src_lock = project_dir.join(lockfile);
        let dst_lock = worktree_path.join(lockfile);
        if src_lock.is_file() {
            let Ok(src_bytes) = std::fs::read(&src_lock) else {
                return false;
            };
            let Ok(dst_bytes) = std::fs::read(&dst_lock) else {
                return false;
            };
            if src_bytes != dst_bytes {
                return false;
            }
            matched = true;
        }
    }
    if !matched {
        return false;
    }
    create_dir_link(&source_modules, &target_modules).is_ok()
}

#[cfg(windows)]
fn create_dir_link(source: &Path, target: &Path) -> std::io::Result<()> {
    let mut cmd = std::process::Command::new("cmd");
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::silent_process::CREATE_NO_WINDOW);
    }
    let status = cmd
        .args([
            "/C",
            "mklink",
            "/J",
            &target.to_string_lossy(),
            &source.to_string_lossy(),
        ])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("mklink /J falhou"))
    }
}

#[cfg(not(windows))]
fn create_dir_link(source: &Path, target: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(source, target)
}

// Só caminhos literais e relativos ao repositório: glob, negação e saída da pasta ficam de fora.
pub(crate) fn worktree_include_entries(project_dir: &Path) -> Vec<PathBuf> {
    let Ok(raw) = std::fs::read_to_string(project_dir.join(WORKTREE_INCLUDE_FILE)) else {
        return Vec::new();
    };
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with('!'))
        .filter(|line| !line.contains(INCLUDE_PATTERN_CHARS))
        .map(|line| PathBuf::from(line.trim_start_matches("./")))
        .filter(|path| {
            path.components()
                .all(|component| matches!(component, std::path::Component::Normal(_)))
        })
        .collect()
}

fn copy_included_with_extra(
    project_dir: &Path,
    worktree_path: &Path,
    extra_paths: &[PathBuf],
) -> Result<(), WorktreeError> {
    let mut seen = HashSet::new();
    for relative in worktree_include_entries(project_dir)
        .into_iter()
        .chain(extra_paths.iter().cloned())
    {
        if !seen.insert(relative.clone()) {
            continue;
        }
        let source = project_dir.join(&relative);
        let target = worktree_path.join(&relative);
        if !source.exists() || target.exists() {
            continue;
        }
        copy_path(&source, &target).map_err(|error| {
            WorktreeError::CopyFailed(format!("{}: {error}", relative.display()))
        })?;
    }
    Ok(())
}

// Link simbólico dentro de pasta copiada é ignorado: evita laço e cópia de algo fora do projeto.
fn copy_path(source: &Path, target: &Path) -> std::io::Result<()> {
    if source.is_dir() {
        std::fs::create_dir_all(target)?;
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            if entry.file_type()?.is_symlink() {
                continue;
            }
            copy_path(&entry.path(), &target.join(entry.file_name()))?;
        }
        return Ok(());
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(source, target).map(|_| ())
}

// Leva o que ainda não foi commitado na origem (staged, unstaged e arquivos novos) sem mexer na origem.
async fn carry_changes(git_path: &Path, source: &Path, target: &Path) -> Result<(), WorktreeError> {
    let diff = run(git_path, &["diff", "HEAD", "--binary"], Some(source), None)
        .await
        .map_err(spawn_error)?;
    if !diff.status.success() {
        return Err(WorktreeError::Git(tail(&diff)));
    }
    if !diff.stdout.is_empty() {
        let patch = std::env::temp_dir().join(format!(
            "vokia-carry-{}-{}.patch",
            std::process::id(),
            NEXT_PATCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        std::fs::write(&patch, &diff.stdout)
            .map_err(|error| WorktreeError::CopyFailed(error.to_string()))?;
        let patch_arg = patch.to_string_lossy().into_owned();
        let applied = git(
            git_path,
            target,
            &["apply", "--binary", "--whitespace=nowarn", &patch_arg],
        )
        .await;
        let _ = std::fs::remove_file(&patch);
        applied?;
    }
    let untracked = run(
        git_path,
        &["ls-files", "--others", "--exclude-standard", "-z"],
        Some(source),
        None,
    )
    .await
    .map_err(spawn_error)?;
    if !untracked.status.success() {
        return Err(WorktreeError::Git(tail(&untracked)));
    }
    for raw in untracked.stdout.split(|byte| *byte == 0).filter(|raw| !raw.is_empty()) {
        let relative = String::from_utf8_lossy(raw).into_owned();
        copy_path(&source.join(&relative), &target.join(&relative))
            .map_err(|error| WorktreeError::CopyFailed(format!("{relative}: {error}")))?;
    }
    Ok(())
}

pub(crate) async fn current_branch_of(worktree_path: &Path) -> Option<String> {
    let git_path = find_git().ok()?;
    git(&git_path, worktree_path, &["branch", "--show-current"])
        .await
        .ok()
        .filter(|branch| !branch.is_empty())
}

const MAX_BRANCH_OPTIONS: usize = 200;
const REMOTE_HEAD_SUFFIX: &str = "/HEAD";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchOption {
    pub name: String,
    pub remote: bool,
    pub current: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeEntry {
    pub path: String,
    pub branch: Option<String>,
    pub head: String,
    pub is_main: bool,
    pub dirty: bool,
    pub item_id: Option<String>,
}

pub async fn list_branches(project_dir: &Path) -> Result<Vec<BranchOption>, WorktreeError> {
    let git_path = find_git()?;
    let raw = git(
        &git_path,
        project_dir,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname)\t%(refname:short)\t%(HEAD)",
            "refs/heads",
            "refs/remotes",
        ],
    )
    .await?;
    Ok(raw
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let full = parts.next()?;
            let name = parts.next()?.trim();
            let head = parts.next().unwrap_or_default().trim();
            let remote = full.starts_with(REMOTES_REF_PREFIX);
            if name.is_empty() || (remote && full.ends_with(REMOTE_HEAD_SUFFIX)) {
                return None;
            }
            Some(BranchOption {
                name: name.to_string(),
                remote,
                current: head == "*",
            })
        })
        .take(MAX_BRANCH_OPTIONS)
        .collect())
}

// Lê `git worktree list --porcelain`: o primeiro bloco é o checkout principal; bare e prunable ficam de fora.
pub async fn list_worktrees(project_dir: &Path) -> Result<Vec<WorktreeEntry>, WorktreeError> {
    let git_path = find_git()?;
    let raw = git(&git_path, project_dir, &["worktree", "list", "--porcelain"]).await?;
    let mut entries = Vec::new();
    for block in raw.split("\n\n") {
        let mut path = None;
        let mut head = String::new();
        let mut branch = None;
        let mut skip = false;
        for line in block.lines() {
            if let Some(value) = line.strip_prefix("worktree ") {
                path = Some(value.to_string());
            } else if let Some(value) = line.strip_prefix("HEAD ") {
                head = value.to_string();
            } else if let Some(value) = line.strip_prefix("branch ") {
                branch = Some(value.strip_prefix("refs/heads/").unwrap_or(value).to_string());
            } else if line == "bare" || line.starts_with("prunable") {
                skip = true;
            }
        }
        let Some(path) = path.filter(|_| !skip) else {
            continue;
        };
        let dirty = !git(&git_path, Path::new(&path), &["status", "--porcelain"])
            .await
            .unwrap_or_default()
            .is_empty();
        entries.push(WorktreeEntry {
            is_main: entries.is_empty(),
            path,
            branch,
            head,
            dirty,
            item_id: None,
        });
    }
    Ok(entries)
}

fn item_lock(path: &Path) -> Arc<AsyncMutex<()>> {
    let mut locks = ITEM_LOCKS.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(locks.entry(path.to_path_buf()).or_default())
}

// Mesmo card, mesma pasta: a trava faz a segunda chamada esperar a primeira; depois reaproveita o worktree criado.
pub async fn ensure(
    project_dir: &Path,
    worktrees_root: &Path,
    item_id: &str,
    setup_command: Option<&str>,
) -> Result<Worktree, WorktreeError> {
    ensure_with_options(
        project_dir,
        worktrees_root,
        item_id,
        setup_command,
        &WorktreeAccelerate::default(),
    )
    .await
}

pub async fn ensure_with_options(
    project_dir: &Path,
    worktrees_root: &Path,
    item_id: &str,
    setup_command: Option<&str>,
    accelerate: &WorktreeAccelerate,
) -> Result<Worktree, WorktreeError> {
    let name = safe_name(item_id);
    let path = worktrees_root.join(&name);
    let lock = item_lock(&path);
    let _guard = lock.lock().await;
    if path.is_dir() {
        let branch = current_branch_of(&path)
            .await
            .unwrap_or_else(|| format!("{BRANCH_PREFIX}{name}"));
        return Ok(Worktree { branch, path });
    }
    create_with_options(
        project_dir,
        worktrees_root,
        item_id,
        &WorktreeRequest::default(),
        setup_command,
        accelerate,
    )
    .await
}

// Só sai o que está integrado à base e sem alterações: trabalho não commitado ou commit fora da base devolve a
// decisão a quem pediu, e pasta e branch ficam como estavam.
pub async fn remove(
    project_dir: &Path,
    worktree_path: &Path,
    branch: &str,
    base: &str,
) -> Result<RemoveOutcome, WorktreeError> {
    let git_path = find_git()?;
    let worktree_exists = worktree_path.is_dir();
    if worktree_exists {
        let pending = git(&git_path, worktree_path, &["status", "--porcelain"]).await?;
        if !pending.is_empty() {
            return Err(WorktreeError::UncommittedChanges(worktree_path.to_path_buf()));
        }
    }
    let commits = if branch_exists(&git_path, project_dir, branch).await? {
        let range = format!("{base}..{branch}");
        let count = git(&git_path, project_dir, &["rev-list", "--count", &range]).await?;
        count
            .parse::<u32>()
            .map_err(|_| WorktreeError::Git(format!("contagem de commits inválida: {count}")))?
    } else {
        0
    };
    if commits > 0 {
        return Ok(RemoveOutcome::BranchKept { commits });
    }
    if worktree_exists {
        let path_arg = worktree_path.to_string_lossy();
        git(
            &git_path,
            project_dir,
            &["worktree", "remove", "--force", &path_arg],
        )
        .await?;
    }
    // Branch que o usuário escolheu (de PR ou já existente) é dele: sai só o worktree.
    if branch.starts_with(BRANCH_PREFIX) && branch_exists(&git_path, project_dir, branch).await? {
        git(&git_path, project_dir, &["branch", "-D", branch]).await?;
    }
    release_port(worktree_path);
    Ok(RemoveOutcome::Removed)
}

// Resultado da limpeza feita ao concluir um card: nada havia, saiu, ou ficou com o motivo.
#[derive(Debug, PartialEq, Eq)]
pub enum CleanupOutcome {
    Absent,
    Removed,
    Kept(String),
}

// Limpa o worktree e a branch vokia/<item> de um card concluído, contra a branch atual do projeto (a base).
// Nunca apaga trabalho: pendência e commit fora da base mantêm tudo e voltam como motivo.
pub async fn cleanup_done(
    project_dir: &Path,
    worktrees_root: &Path,
    item_id: &str,
) -> Result<CleanupOutcome, WorktreeError> {
    let (outcome, _) =
        cleanup_done_with_teardown(project_dir, worktrees_root, item_id, None).await?;
    Ok(outcome)
}

pub async fn cleanup_done_with_teardown(
    project_dir: &Path,
    worktrees_root: &Path,
    item_id: &str,
    teardown_command: Option<&str>,
) -> Result<(CleanupOutcome, Option<String>), WorktreeError> {
    if !is_git_repo(project_dir).await {
        return Ok((CleanupOutcome::Absent, None));
    }
    let name = safe_name(item_id);
    let path = worktrees_root.join(&name);
    let default_branch = format!("{BRANCH_PREFIX}{name}");
    let branch = match current_branch_of(&path).await {
        Some(branch) => branch,
        None => default_branch,
    };
    let git_path = find_git()?;
    if !path.exists() && !branch_exists(&git_path, project_dir, &branch).await? {
        return Ok((CleanupOutcome::Absent, None));
    }
    let base = git(&git_path, project_dir, &["branch", "--show-current"]).await?;
    if base.is_empty() {
        return Ok((
            CleanupOutcome::Kept("o projeto não está numa branch base".to_string()),
            None,
        ));
    }
    let teardown_warning = match teardown_command.map(str::trim).filter(|text| !text.is_empty()) {
        Some(command) if path.is_dir() => {
            let envs = worktree_env(project_dir, &path, item_id);
            run_teardown(&path, command, &envs).await
        }
        _ => None,
    };
    let outcome = match remove(project_dir, &path, &branch, &base).await {
        Ok(RemoveOutcome::Removed) => {
            let _ = crate::orchestrator::git_checkpoint::delete_card_checkpoints(project_dir, item_id);
            CleanupOutcome::Removed
        }
        Ok(RemoveOutcome::BranchKept { commits }) => CleanupOutcome::Kept(format!(
            "a branch {branch} tem {commits} commit(s) que não estão em {base}"
        )),
        Err(WorktreeError::UncommittedChanges(_)) => {
            CleanupOutcome::Kept("o worktree tem alterações não commitadas".to_string())
        }
        Err(error) => return Err(error),
    };
    Ok((outcome, teardown_warning))
}

// Varredura de worktrees mortos: poda referências órfãs no git e limpa pastas cujo card já foi concluído, arquivado ou removido.
pub async fn sweep_dead_worktrees(
    project_dir: &Path,
    worktrees_root: &Path,
    active_item_ids: &HashSet<String>,
) -> Result<Vec<String>, WorktreeError> {
    if !is_git_repo(project_dir).await {
        return Ok(Vec::new());
    }
    let git_path = find_git()?;
    let _ = git(&git_path, project_dir, &["worktree", "prune"]).await;
    if !worktrees_root.is_dir() {
        return Ok(Vec::new());
    }
    let active_safe: HashSet<String> = active_item_ids.iter().map(|id| safe_name(id)).collect();
    let entries = match std::fs::read_dir(worktrees_root) {
        Ok(entries) => entries,
        Err(_) => return Ok(Vec::new()),
    };
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if active_safe.contains(&name) {
            continue;
        }
        if matches!(cleanup_done(project_dir, worktrees_root, &name).await, Ok(CleanupOutcome::Removed)) {
            removed.push(name);
        }
    }
    let _ = git(&git_path, project_dir, &["worktree", "prune"]).await;
    Ok(removed)
}

#[cfg(test)]
#[path = "../../tests/worktree_tests.rs"]
mod tests;
