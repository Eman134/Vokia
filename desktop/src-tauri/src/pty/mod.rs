pub mod command_builder;
pub mod initial_context;
pub mod manager;
pub mod session_resume;

pub use manager::{
    OutputScreen, PtyManager, PtyRestoreWorkspaceResult, PtySessionInfo, PtySpawnRequest,
    PtyWorkspaceSnapshot, PtyWorkspaceState, PtyWorkspaceStateUpdate,
};

pub const PTY_EXIT_EVENT: &str = "vokia://pty-exit";
pub const PTY_SESSION_UPDATED_EVENT: &str = "vokia://pty-session-updated";

#[cfg(test)]
#[path = "../../tests/pty_workspace_tests.rs"]
mod workspace_tests;
