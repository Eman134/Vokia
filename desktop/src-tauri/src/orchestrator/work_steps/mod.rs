mod block;
mod budget;
mod collector;
mod handoff;
mod history_tree;
mod redact;
mod sections;
mod step;
mod text;

pub use collector::WorkStepCollector;
pub use budget::HandoffBudgets;
pub use handoff::{build_handoff_packet, build_handoff_packet_with, HandoffInput, HandoffMessage};
pub(in crate::orchestrator) use sections::recent_section;
pub use text::preserve_head_and_tail;
#[cfg(test)]
pub use step::WorkStep;

pub const MAX_STEP_CHARS: usize = 1_000;
pub const MAX_TURN_WORK_STEPS_CHARS: usize = 4_000;
pub const MAX_COMMAND_OUTPUT_TAIL_CHARS: usize = 600;

pub const WORK_STEPS_OPEN: &str = "[work steps]";
pub const WORK_STEPS_CLOSE: &str = "[end work steps]";

pub const HANDOFF_MAX_CHARS: usize = 32_000;
pub const HANDOFF_RECENT_BUDGET: usize = 24_000;
pub const HANDOFF_OLDER_BUDGET: usize = 4_000;
pub const HANDOFF_WORK_STEPS_BUDGET: usize = 2_000;
pub const HANDOFF_CONTINUITY_BUDGET: usize = 2_000;

#[cfg(test)]
#[path = "../../../tests/work_steps_tests.rs"]
mod tests;
