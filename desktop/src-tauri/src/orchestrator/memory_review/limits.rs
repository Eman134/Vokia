use std::sync::atomic::AtomicU64;

pub const MAX_MEMORIES_CHARS: usize = 12_000;
pub const MAX_MESSAGES_CHARS: usize = 24_000;
pub const MAX_WORK_STEPS: usize = 80;
pub const MAX_WORK_STEPS_CHARS: usize = 16_000;
pub const IDLE_REVIEW_SECS: u64 = 15 * 60;
pub const IDLE_MIN_NEW_TURNS: u32 = 3;
pub(super) const IDLE_WATCHER_INTERVAL_SECS: u64 = 60;
pub(super) const SKILL_DIR_NAME: &str = ".vokia/skills";
pub(super) const SKILL_FILE_NAME: &str = "SKILL.md";

pub(super) static NEXT_LEARNING_ID: AtomicU64 = AtomicU64::new(1);
