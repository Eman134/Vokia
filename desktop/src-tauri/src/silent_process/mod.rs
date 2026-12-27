mod batch_syntax;
mod build_gate;
mod build_quota;
mod command;
mod priority;
mod shim;

#[cfg(windows)]
pub use command::CREATE_NO_WINDOW;
pub use build_gate::{classify_command, global_build_gate, CommandWeight};
pub use build_quota::{build_quota_env, spawn_quota_recovery};
pub use command::{
    configure_std_command, configure_tokio_command, share_build_quota, spawn_for_agent,
    spawn_silent, SilentChild, SilentChildStderr, SilentChildStdin, SilentChildStdout,
};
pub use priority::lower_priority;
#[cfg(test)]
pub use shim::parse_cmd_shim;
pub use shim::resolve_direct_executable;
