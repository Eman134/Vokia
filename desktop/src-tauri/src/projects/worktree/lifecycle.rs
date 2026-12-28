use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex as StdMutex, PoisonError};

use tokio::sync::Mutex as AsyncMutex;

use crate::i18n::{self, Locale};

use super::create::{WorktreeRequest, create_with_options};
use super::error::WorktreeError;
use super::git::{branch_exists, current_branch_of, find_git, git, is_git_repo, safe_name};
use super::layout::BRANCH_PREFIX;
use super::setup_env::{WorktreeAccelerate, release_port, run_teardown, worktree_env};

// Uma trava por pasta de card: réplicas do mesmo card esperam uma só criação; cards diferentes não se bloqueiam.
pub(super) static ITEM_LOCKS: LazyLock<StdMutex<HashMap<PathBuf, Arc<AsyncMutex<()>>>>> =
    LazyLock::new(|| StdMutex::new(HashMap::new()));

pub struct Worktree {
    #[cfg_attr(not(test), allow(dead_code))] // lido só nos testes
    pub branch: String,
    pub path: PathBuf,
}

pub enum RemoveOutcome {
    Removed,
    BranchKept { commits: u32 },
}

pub(super) fn item_lock(path: &Path) -> Arc<AsyncMutex<()>> {
    let mut locks = ITEM_LOCKS.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(locks.entry(path.to_path_buf()).or_default())
}

// Mesmo card, mesma pasta: a trava faz a segunda chamada esperar a primeira; depois reaproveita o worktree criado.
#[cfg_attr(not(test), allow(dead_code))]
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
        None,
    )
    .await
}

// base_ref: de onde a branch do card nasce quando o worktree ainda não existe; None parte da branch atual.
pub async fn ensure_with_options(
    project_dir: &Path,
    worktrees_root: &Path,
    item_id: &str,
    setup_command: Option<&str>,
    accelerate: &WorktreeAccelerate,
    base_ref: Option<&str>,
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
        &WorktreeRequest {
            base_ref: base_ref.map(str::to_string),
            ..WorktreeRequest::default()
        },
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
            .map_err(|_| WorktreeError::InvalidCommitCount(count.clone()))?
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
    Kept(KeepReason),
}

#[derive(Debug, PartialEq, Eq)]
pub enum KeepReason {
    NoBaseBranch,
    UnmergedCommits { branch: String, commits: u32, base: String },
    UncommittedChanges,
}

impl KeepReason {
    pub fn localized(&self, locale: Locale) -> String {
        match self {
            KeepReason::NoBaseBranch => i18n::text(locale, "cardWorkspace.keepReasons.noBaseBranch").to_string(),
            KeepReason::UnmergedCommits { branch, commits, base } => i18n::format(
                locale,
                "cardWorkspace.keepReasons.unmergedCommits",
                &[("branch", branch), ("commits", &commits.to_string()), ("base", base)],
            ),
            KeepReason::UncommittedChanges => {
                i18n::text(locale, "cardWorkspace.keepReasons.uncommittedChanges").to_string()
            }
        }
    }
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
            CleanupOutcome::Kept(KeepReason::NoBaseBranch),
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
        Ok(RemoveOutcome::BranchKept { commits }) => {
            CleanupOutcome::Kept(KeepReason::UnmergedCommits { branch, commits, base })
        }
        Err(WorktreeError::UncommittedChanges(_)) => {
            CleanupOutcome::Kept(KeepReason::UncommittedChanges)
        }
        Err(error) => return Err(error),
    };
    Ok((outcome, teardown_warning))
}

// Worktree aberto pelo usuário não é de card nenhum: a marca, no diretório git dele, o tira da varredura.
const MANUAL_MARKER: &str = "vokia-manual";

async fn marker_path(git_path: &Path, worktree_path: &Path) -> Result<PathBuf, WorktreeError> {
    let admin = git(git_path, worktree_path, &["rev-parse", "--absolute-git-dir"]).await?;
    Ok(PathBuf::from(admin).join(MANUAL_MARKER))
}

pub async fn mark_manual(worktree_path: &Path) -> Result<(), WorktreeError> {
    let marker = marker_path(&find_git()?, worktree_path).await?;
    std::fs::write(marker, "").map_err(|error| WorktreeError::Io(error.to_string()))
}

async fn is_manual(git_path: &Path, worktree_path: &Path) -> bool {
    marker_path(git_path, worktree_path).await.is_ok_and(|marker| marker.is_file())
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
        if active_safe.contains(&name) || is_manual(&git_path, &path).await {
            continue;
        }
        if matches!(cleanup_done(project_dir, worktrees_root, &name).await, Ok(CleanupOutcome::Removed)) {
            removed.push(name);
        }
    }
    let _ = git(&git_path, project_dir, &["worktree", "prune"]).await;
    Ok(removed)
}
