mod detection;
mod engine;
mod model;
mod prompts;
mod questions;
mod registry;
mod signals;

pub use detection::{is_approval_wait, is_waiting_for_human};
pub use questions::{plain_line, question_count, reply_questions};
pub use engine::PlanContinuation;
pub use model::{load_continuation_config, ContinuationDecision, ContinuationTrigger, TurnEndInput, TurnFailureKind};
pub(in crate::orchestrator) use registry::ContinuationGuard;
pub use registry::ContinuationRegistry;
pub use signals::{changed_project, classify_turn_failure, executed_action_tool, has_verification_evidence};

pub const DEFAULT_CONTINUATION_ENABLED: bool = true;
pub const DEFAULT_CONTINUATION_MAX_COUNT: u32 = 5;
pub const MAX_CONTINUATION_MAX_COUNT: u32 = 50;
pub const MAX_NEXT_STEP_NUDGES: u32 = 2;
pub const MAX_FINISH_CHECK_NUDGES: u32 = 3;
pub const MAX_PLAN_SAVE_NUDGES: u32 = 2;
pub const MAX_RECOVERY_NUDGES: u32 = 1;
pub const NEXT_STEP_MAX_CHARS: usize = 400;

#[cfg(test)]
#[path = "../../../tests/continuation_tests.rs"]
mod tests;
