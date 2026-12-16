use std::path::{Path, PathBuf};

use super::git::safe_name;

pub(super) const TEMP_DIR: &str = "temp";
pub(super) const WORKTREES_DIR: &str = "worktrees";
pub(crate) const BRANCH_PREFIX: &str = "vokia/";
pub(super) const MAX_PATH_CHARS: usize = 260;

// Pasta onde ficam os worktrees de um projeto; o agente trabalha e lista dentro dela.
pub(crate) fn project_worktrees_dir(data_dir: &Path, project_id: i64) -> PathBuf {
    data_dir.join(TEMP_DIR).join(WORKTREES_DIR).join(project_id.to_string())
}

pub(crate) fn worktree_path_for(worktrees_root: &Path, item_id: &str) -> PathBuf {
    worktrees_root.join(safe_name(item_id))
}
