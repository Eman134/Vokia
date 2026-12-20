

mod limits;
mod trigger;
mod guard;
mod provider_pick;
mod redaction;
mod prompt;
mod parse;
mod skills;
mod cleanup;
mod dedup;
mod persist;
mod suggestions;
mod scheduling;
mod review_run;

pub use trigger::{ReviewTrigger, ReviewOutcome};
pub use suggestions::{apply_learning_suggestion_on_db, dismiss_learning_suggestion_on_db};
pub use scheduling::{capture_review_snapshot, schedule_memory_review, on_turn_completed_for_learning, spawn_memory_review_idle_watcher};
pub use cleanup::propose_stale_memory_cleanup;
pub use review_run::run_memory_review_for_project;

#[cfg(test)]
#[path = "../../../tests/memory_review_tests.rs"]
mod tests;

