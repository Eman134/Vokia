mod access;
mod file_content;
mod file_diff;
mod file_ops;
mod file_read;
mod git_parse;
mod git_repo;
mod git_sync;
mod git_sync_failure;
mod git_sync_progress;
mod git_totals;
mod handlers;
mod history;
mod listing;
mod repo;
mod search;
mod status;
mod symbol_index;
mod walk;

pub(crate) use file_ops::{delete_workspace_file_exec, WORKSPACE_TREE_CHANGED_EVENT};
pub(crate) use file_read::read_workspace_file_exec;
pub(crate) use git_parse::{parse_unified_diff, WorkspaceDiffLine};
pub use handlers::*;
pub use history::*;
pub(crate) use listing::list_workspace_dir_exec;
pub use repo::*;
pub(crate) use search::search_code_exec;
pub(crate) use status::workspace_git_status_exec;
pub(crate) use symbol_index::{find_symbol_exec, symbol_overview_exec, OverviewFile};

#[cfg(test)]
mod file_diff_tests;
#[cfg(test)]
mod git_sync_tests;
#[cfg(test)]
mod tests;
