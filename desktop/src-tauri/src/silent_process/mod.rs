mod batch_syntax;
mod command;
mod shim;

#[cfg(windows)]
pub use command::CREATE_NO_WINDOW;
pub use command::{
    configure_std_command, configure_tokio_command, spawn_silent, SilentChild, SilentChildStderr,
    SilentChildStdin, SilentChildStdout,
};
#[cfg(test)]
pub use shim::parse_cmd_shim;
pub use shim::resolve_direct_executable;
