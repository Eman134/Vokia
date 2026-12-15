

mod catalog;
mod model;
mod error;
mod naming;
mod validation;
mod team;
mod registry;
mod storage;
mod loading;
mod registry_builtin;

pub(crate) use catalog::AGENT_ID_RENAMES;
pub use model::{Agent, AgentProfile, AgentDraft, CliPreset, TeamListing};
pub use error::AgentError;
pub(crate) use naming::{canonical_agent_id, replica_of, is_agent_or_replica, replica_id};
pub use naming::name_key;
pub(crate) use validation::{ROLE_MIN_CHARS, ROLE_MAX_CHARS};
pub use team::Team;
pub(crate) use team::join_items;
pub use registry::AgentRegistry;
pub use registry_builtin::BuiltinLlmChoice;
pub(crate) use storage::write_atomic;
#[cfg(test)]
pub use model::{NotificationKind, presets, should_notify_agent};

