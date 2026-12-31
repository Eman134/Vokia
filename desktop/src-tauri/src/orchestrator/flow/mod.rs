// Só declara submódulos e reexporta o que o orquestrador usa: lógica nova entra num submódulo próprio.

mod batch;
mod card_sweep;
mod channel;
mod chosen_worktree;
mod command_confirmation;
mod decisions;
mod dispatch;
mod exchange;
mod fast_path;
mod instance_pick;
mod intake;
mod job_queue;
mod lifecycle;
mod metrics;
mod parallel;
mod provider_switch;
mod persist;
mod replica_delegation;
mod restore;
mod rules;
mod runner;
mod steering;
mod stop;
mod waiter_sweep;
mod waiting;
mod watchdog;
mod workspace;
mod worktree_context;

pub(in crate::orchestrator) use batch::*;
pub(crate) use batch::base_agent;
pub use command_confirmation::ConfirmationBatches;
pub(in crate::orchestrator) use steering::requeue_steer;
pub use decisions::{answer_decision_in_room, dismiss_decision};
#[cfg(test)]
pub(crate) use decisions::{answer_decision, matches_expected_room};
pub(in crate::orchestrator) use dispatch::{dispatch_flow, dispatch_notice, dispatch_request};
pub(in crate::orchestrator) use exchange::profile_of;
pub use instance_pick::request_target;
pub use intake::handle_request;
pub(crate) use chosen_worktree::is_project_worktree;
pub(crate) use intake::{handle_request_from, release_held};
pub use lifecycle::report_failure;
pub(crate) use lifecycle::forget_project;
pub(in crate::orchestrator) use lifecycle::{load_orchestration, stop_with_error};
pub(crate) use metrics::{active_instances, all_active_instances, has_flow, queue_metrics, QueueMetricsSnapshot};
#[cfg(test)]
pub(crate) use persist::autosave_pending;
pub(crate) use persist::{restore_pending, save_pending, spawn_pending_autosave};
pub(crate) use restore::restore_flow_queue;
pub(crate) use stop::{stop_agent_turn, stop_task_flow};
pub(in crate::orchestrator) use stop::clear_obsolete_card_wakes;
pub(in crate::orchestrator) use waiting::drain_all_waiting;
pub(crate) use waiting::drain_waiting_for_project;
pub(crate) use watchdog::{
    emit_stage, publish_plan_stage_change, publish_stage, schedule_done_cleanup, set_stage_state,
    spawn_dead_worktree_sweeper, spawn_delegation_watchdog,
};
pub(in crate::orchestrator) use watchdog::spawn_stage_request;

#[cfg(test)]
use self::{
    channel::{with_channel_note, FoundChannel},
    dispatch::new_delegation,
    instance_pick::pick_ember_instance,
    job_queue::{combine_queued_jobs, drain_next_jobs_with_db},
    stop::abandon_flow,
    watchdog::{stage_is_moving, sweep_silent_delegations},
    worktree_context::resolve_worktree_context,
};

#[cfg(test)]
#[path = "../../../tests/flow_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/delegation_watchdog_tests.rs"]
mod watchdog_tests;

#[cfg(test)]
#[path = "../../../tests/flow_steer_tests.rs"]
mod steer_tests;
