pub mod command_builder;
pub mod initial_context;
pub mod manager;

pub use manager::{PtyManager, PtySessionInfo, PtySpawnRequest};

pub const PTY_OUTPUT_EVENT: &str = "vokia://pty-output";
pub const PTY_EXIT_EVENT: &str = "vokia://pty-exit";
