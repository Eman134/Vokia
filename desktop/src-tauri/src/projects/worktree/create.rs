use std::path::{Path, PathBuf};

use super::copy::{carry_changes, copy_included_with_extra, parse_copy_paths, try_link_node_modules};
use super::error::WorktreeError;
use super::git::{DEFAULT_REMOTE, REMOTES_REF_PREFIX, branch_exists, fetch, find_git, git, refresh_remote_ref, safe_name, spawn_error, validate_branch_name};
use super::layout::{BRANCH_PREFIX, MAX_PATH_CHARS};
use super::lifecycle::Worktree;
use super::setup_env::{WorktreeAccelerate, release_port, run_setup, worktree_env_with_options};
use super::super::process::run;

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
pub(super) struct Checkout {
    pub(super) branch: String,
    pub(super) created: bool,
    pub(super) start: Option<String>,
}

pub(super) async fn existing_checkout(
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

// Ordem de prioridade: PR, ref escolhida, HEAD da cópia de origem, branch atual do projeto.
pub(super) async fn resolve_start(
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

pub(super) async fn prepare(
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
