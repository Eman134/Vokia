mod activity;
mod ask;
mod command;
mod connectivity;
mod console;
mod control;
mod error;
mod live_session;
mod output;
mod reset_time;
mod role_file;
mod session_cost;
mod stream;
mod turn_meter;

pub use activity::{ToolActivity, ToolCategory, ToolDetail, ToolStatus, TurnActivity};
pub(crate) use activity::{app_command, tool_args_summary, unwrap_mcp_proxy};
pub use ask::ask;
#[cfg(test)]
pub(crate) use command::agent_command;
pub(crate) use command::{base_command, base_command_for_provider, isolated_listing_args, timeout_for};
pub use command::{
    has_active_child_process, kill_process_tree, list_descendant_processes, process_started_at_ms, Access,
    MAX_DESCENDANT_PROCESSES,
    ProjectAccess,
};
#[cfg(windows)]
pub use command::is_any_process_running;
pub(crate) use connectivity::is_reachable;
pub use console::{ConsoleKind, ConsoleLine};
pub use control::{PermissionRequest, PermissionVerdict};
pub use error::{classify_provider_error, is_limit_notice_reply, ClaudeError};
pub use live_session::{LiveSession, LiveTextChunk};
pub(crate) use output::cli_message;
pub use stream::{LimitName, LimitWindow, RateLimits, Reply, TurnUsage, UsageLimit};
