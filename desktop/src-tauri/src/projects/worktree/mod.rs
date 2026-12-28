

mod error;
mod git;
mod setup_env;
mod layout;
mod cache;
mod create;
mod copy;
mod listing;
mod lifecycle;

pub use error::WorktreeError;
pub use git::{is_git_repo, can_branch};
pub(crate) use setup_env::{cargo_cache_envs, cargo_target_env};
pub use setup_env::WorktreeAccelerate;
pub(crate) use layout::{BRANCH_PREFIX, project_worktrees_dir, worktree_path_for};
pub use create::{WorktreeRequest, CopySource, create_with_options};
pub(crate) use copy::worktree_include_entries;
pub(crate) use listing::canonical;
pub use listing::{BranchOption, WorktreeEntry, list_branches, list_worktrees};
pub use lifecycle::{ensure_with_options, mark_manual, CleanupOutcome, cleanup_done_with_teardown, sweep_dead_worktrees};
#[cfg(test)]
pub use lifecycle::cleanup_done;

#[cfg(test)]
#[path = "../../../tests/worktree_tests.rs"]
mod tests;

