

mod session;
mod registry;
mod workspace;
mod lifecycle;
mod session_ids;
mod slot_spawn;
mod output_pump;

pub use session::{PtySpawnRequest, PtySessionInfo, PtyWorkspaceState, PtyWorkspaceStateUpdate, PtyWorkspaceSnapshot, PtyRestoreWorkspaceResult};
pub use registry::PtyManager;
pub use session_ids::spawn_session_tracker;

#[cfg(test)]
mod tests;

