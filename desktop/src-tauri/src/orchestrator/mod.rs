pub(crate) use adapters::inject_optional_vokia_env;
#[cfg(test)]
pub(crate) mod adapters;
#[cfg(not(test))]
mod adapters;
mod agent_session;
mod archive;
pub(crate) mod artifact_triage;
mod checkpoint;
pub(crate) mod command_consent;
mod console;
pub(crate) mod continuation;
pub(crate) mod advisor;
pub(crate) mod advisor_config;
pub(crate) mod delegation_brief;
pub(crate) mod economy;
pub(crate) mod economy_config;
mod decision_dedup;
pub(crate) mod decision_store;
mod emit;
pub(crate) mod ephemeral_context;
pub(crate) mod ephemeral_decision;
pub(crate) mod ephemeral_direct;
mod ephemeral_session;
pub(crate) mod instruction_excerpt;
pub(crate) mod project_instructions;
pub(crate) mod ephemeral_delegation_gate;
mod ephemeral_llm;
pub(crate) mod ephemeral_prompt;
pub(crate) mod ephemeral_progress;
mod progress_recorder;
mod ephemeral_role;
pub(crate) mod ephemeral_routing;
pub(crate) mod ephemeral_runtime;
pub(crate) mod steer_registry;
pub(crate) mod turn_segment;
pub(crate) mod ephemeral_turn;
mod error;
pub(crate) mod fallback;
pub(crate) mod firecrawl_consent;
mod flow;
pub(crate) mod card_diff;
pub(crate) mod git_checkpoint;
pub(crate) mod pr_watch;
pub(crate) mod verification_gate;
mod goal;
mod loop_guard;
mod markers;
pub mod memory_review;
pub mod repo_scan;
pub(crate) mod plan_approval;
mod plan_stages;
pub(crate) mod project_context;
mod prompts;
mod questionnaire;
pub(crate) mod routing;
mod runs;
pub(crate) mod task_card;
mod task_card_updates;
mod session_policy;
mod session_pool;
mod shutdown;
pub(crate) mod step_labels;
mod text_fallback;
pub(crate) mod turn_plan;
mod turns;
pub(crate) mod validation;
pub(crate) mod web_search;
pub(crate) mod work_steps;

pub(crate) use adapters::test_persistent_provider;
pub(crate) use archive::remove_archive;
pub(crate) use emit::{
    emit, emit_artifacts_changed, emit_backlog_changed, emit_feed_note, emit_message,
    reconcile_waiting, record_agent_state, agent_channel, MessageScope,
};
pub(crate) use prompts::variables_listing;
pub(crate) use turns::with_cache;
pub use emit::now_millis;
pub use error::{FlowError, RequestOutcome};
pub use flow::{answer_decision_in_room, dismiss_decision, handle_request, report_failure, request_target};
#[cfg(test)]
pub(crate) use flow::answer_decision;
pub(crate) use flow::is_project_worktree;
pub use shutdown::graceful_shutdown;
pub(crate) use flow::{
    clear_obsolete_card_wakes, handle_request_from, publish_plan_stage_change, schedule_done_cleanup,
    spawn_dead_worktree_sweeper, spawn_delegation_watchdog,
};
pub(crate) use memory_review::{
    capture_review_snapshot, schedule_memory_review, spawn_memory_review_idle_watcher,
    ReviewTrigger,
};
pub use runs::resume_run;
pub(crate) use runs::emit_agent_pauses_changed;
pub(crate) use flow::{
    active_instances, all_active_instances, forget_project, has_flow, release_held, restore_pending, spawn_pending_autosave,
    save_pending,
    queue_metrics, restore_flow_queue, stop_agent_turn, stop_task_flow, QueueMetricsSnapshot,
};
pub(crate) use flow::base_agent;
pub use flow::ConfirmationBatches;
pub(crate) use session_pool::{schedule_preload, spawn_idle_reaper, SessionPool};
pub(crate) use validation::return_task;
