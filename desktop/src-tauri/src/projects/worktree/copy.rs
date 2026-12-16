use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::error::WorktreeError;
use super::git::{git, spawn_error};
use super::super::process::{run, tail};

// Mesmo formato do Orca: um caminho literal ignorado pelo git por linha, copiado do checkout principal.
pub(crate) const WORKTREE_INCLUDE_FILE: &str = ".worktreeinclude";
pub(super) const INCLUDE_PATTERN_CHARS: [char; 3] = ['*', '?', '['];
pub(super) static NEXT_PATCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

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
pub(super) fn create_dir_link(source: &Path, target: &Path) -> std::io::Result<()> {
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
pub(super) fn create_dir_link(source: &Path, target: &Path) -> std::io::Result<()> {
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

pub(super) fn copy_included_with_extra(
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
pub(super) fn copy_path(source: &Path, target: &Path) -> std::io::Result<()> {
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
pub(super) async fn carry_changes(git_path: &Path, source: &Path, target: &Path) -> Result<(), WorktreeError> {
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
