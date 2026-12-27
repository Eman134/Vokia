use std::path::{Path, PathBuf};

use super::copy::{copy_path, create_dir_link};

const NODE_LOCKFILES: [&str; 5] = [
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
];

const PYTHON_LOCKFILES: [&str; 4] = [
    "uv.lock",
    "poetry.lock",
    "requirements.txt",
    "pyproject.toml",
];

const LOCAL_ENV_FILES: [&str; 6] = [
    ".env",
    ".env.local",
    ".env.development",
    ".env.development.local",
    ".env.test",
    ".env.test.local",
];

const SHARED_BUILD_CACHE_DIRS: [&str; 4] = [
    ".turbo",
    ".next/cache",
    ".parcel-cache",
    ".vite",
];

const SKIP_SUBDIRS: [&str; 6] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".vokia-cargo-target",
];

// Diretórios candidatos: raiz do projeto + subpastas de 1 nível (ex.: desktop/, apps/, web/) que existam em ambos.
fn candidate_dirs(project_dir: &Path, worktree_path: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::new()];
    let Ok(entries) = std::fs::read_dir(project_dir) else {
        return dirs;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') || SKIP_SUBDIRS.iter().any(|skip| *skip == name_str) {
            continue;
        }
        if worktree_path.join(&name).is_dir() {
            dirs.push(PathBuf::from(name));
        }
    }
    dirs
}

fn lockfiles_match(src_dir: &Path, dst_dir: &Path, lockfiles: &[&str]) -> bool {
    let mut matched = false;
    for lockfile in lockfiles {
        let src_lock = src_dir.join(lockfile);
        let dst_lock = dst_dir.join(lockfile);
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
    matched
}

// Reutiliza `node_modules` via junction/symlink na raiz e em subpastas de 1 nível (monorepos)
// quando o lockfile (npm, pnpm, yarn, bun) é idêntico byte a byte.
pub(crate) fn try_link_node_modules(project_dir: &Path, worktree_path: &Path) -> bool {
    let mut linked_any = false;
    for rel in candidate_dirs(project_dir, worktree_path) {
        let src_dir = if rel.as_os_str().is_empty() {
            project_dir.to_path_buf()
        } else {
            project_dir.join(&rel)
        };
        let dst_dir = if rel.as_os_str().is_empty() {
            worktree_path.to_path_buf()
        } else {
            worktree_path.join(&rel)
        };
        let source_modules = src_dir.join("node_modules");
        let target_modules = dst_dir.join("node_modules");
        if !source_modules.is_dir() || target_modules.exists() {
            continue;
        }
        if lockfiles_match(&src_dir, &dst_dir, &NODE_LOCKFILES)
            && create_dir_link(&source_modules, &target_modules).is_ok()
        {
            linked_any = true;
        }
    }
    linked_any
}

// Copia arquivos `.env*` locais não versionados (estilo Orca/T3) sem sobrescrever arquivos já rastreados.
pub(crate) fn copy_local_env_files(project_dir: &Path, worktree_path: &Path) -> usize {
    let mut copied = 0;
    for rel in candidate_dirs(project_dir, worktree_path) {
        let src_dir = if rel.as_os_str().is_empty() {
            project_dir.to_path_buf()
        } else {
            project_dir.join(&rel)
        };
        let dst_dir = if rel.as_os_str().is_empty() {
            worktree_path.to_path_buf()
        } else {
            worktree_path.join(&rel)
        };
        for env_file in LOCAL_ENV_FILES {
            let src = src_dir.join(env_file);
            let dst = dst_dir.join(env_file);
            if src.is_file() && !dst.exists() && copy_path(&src, &dst).is_ok() {
                copied += 1;
            }
        }
    }
    copied
}

// Compartilha diretórios de cache de build (`.turbo`, `.next/cache`, `.parcel-cache`, `.vite`)
// e virtualenvs Python (`.venv`/`venv` com lockfile idêntico) via junction/symlink entre worktrees.
pub(crate) fn link_shared_build_caches(project_dir: &Path, worktree_path: &Path) -> usize {
    let mut linked = 0;
    for rel in candidate_dirs(project_dir, worktree_path) {
        let src_dir = if rel.as_os_str().is_empty() {
            project_dir.to_path_buf()
        } else {
            project_dir.join(&rel)
        };
        let dst_dir = if rel.as_os_str().is_empty() {
            worktree_path.to_path_buf()
        } else {
            worktree_path.join(&rel)
        };
        for cache_rel in SHARED_BUILD_CACHE_DIRS {
            let src = src_dir.join(cache_rel);
            let dst = dst_dir.join(cache_rel);
            if !src.is_dir() || dst.exists() {
                continue;
            }
            if let Some(parent) = dst.parent() {
                if std::fs::create_dir_all(parent).is_err() {
                    continue;
                }
            }
            if create_dir_link(&src, &dst).is_ok() {
                linked += 1;
            }
        }
        for venv_name in [".venv", "venv"] {
            let src = src_dir.join(venv_name);
            let dst = dst_dir.join(venv_name);
            if src.is_dir()
                && !dst.exists()
                && lockfiles_match(&src_dir, &dst_dir, &PYTHON_LOCKFILES)
                && create_dir_link(&src, &dst).is_ok()
            {
                linked += 1;
            }
        }
    }
    linked
}
