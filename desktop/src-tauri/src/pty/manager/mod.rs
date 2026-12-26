

mod session;
mod registry;
mod workspace;
mod lifecycle;
mod session_ids;
mod slot_spawn;
mod output_pump;
mod output_stream;
mod hibernation;

pub use session::{PtySpawnRequest, PtySessionInfo, PtyWorkspaceState, PtyWorkspaceStateUpdate, PtyWorkspaceSnapshot, PtyRestoreWorkspaceResult};
pub use registry::{OutputScreen, PtyManager};
pub use hibernation::spawn_hibernation;
pub use session_ids::spawn_session_tracker;

#[cfg(test)]
mod tests;

