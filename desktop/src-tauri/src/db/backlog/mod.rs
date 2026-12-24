mod constants;
mod activity_texts;
mod sql;
mod model;
mod labels;
mod cards;
mod plans;
mod plan_cards;
mod plan_stages;
mod agent_cards;
mod rows;
mod board;
mod edit_merge;
mod lifecycle;
mod archive;
mod removal;
mod duplicate;

pub use constants::{BACKLOG_LABEL_MAX_CHARS, BACKLOG_PRIORITIES, BOARD_COLUMNS, AGENT_FORBIDDEN_COLUMNS, PLAN_STATES};
pub use model::{Activity, Criterion, Link, GitRefLinkInput, BacklogItem, ItemPlanInput, BacklogSnapshot, NewCard, AgentActor, CardResponsible, CardOperation, CardOutcome, CardResult};
#[cfg(test)]
pub use model::{Children, LinkedPlan, MicroTask, ScriptBlock};
pub use cards::board_column;
pub(super) use cards::next_card_id;
pub(super) use plan_cards::refresh_children;
pub use plan_stages::{is_stage_finished, is_unstarted};
pub(crate) use plan_stages::plan_stage_number;
pub(super) use plan_stages::{plan_stage_of, sync_plan_stage};
pub(super) use rows::ensure_project;
pub(crate) use rows::parse_activity_timestamp_ms;

#[cfg(test)]
#[path = "../../../tests/plan_note_tests.rs"]
mod plan_note_tests;

#[cfg(test)]
#[path = "../../../tests/git_ref_links_tests.rs"]
mod git_ref_links_tests;
