use serde_json::Value;

use crate::i18n::{command_field, Locale};

use super::schemas::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandPolicy {
    Read,
    ProjectWrite,
    ConfirmByUser,
    UiOnly,
}

impl CommandPolicy {
    pub const fn is_agent_callable(self) -> bool {
        matches!(
            self,
            CommandPolicy::Read | CommandPolicy::ProjectWrite | CommandPolicy::ConfirmByUser
        )
    }
}

pub struct CommandMeta {
    pub domain: &'static str,
    pub name: &'static str,
    pub policy: CommandPolicy,
    pub schema: fn(Locale) -> Value,
}

impl CommandMeta {
    pub fn description(&self, locale: Locale) -> &'static str {
        command_field(locale, self.name, "description")
    }

    pub fn when_to_use(&self, locale: Locale) -> &'static str {
        command_field(locale, self.name, "whenToUse")
    }
}

pub(super) const fn exposed(domain: &'static str, name: &'static str, schema: fn(Locale) -> Value) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        policy: default_policy_for(name),
        schema,
    }
}

pub(super) const fn confirm_by_user(domain: &'static str, name: &'static str, schema: fn(Locale) -> Value) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        policy: CommandPolicy::ConfirmByUser,
        schema,
    }
}

pub(super) const fn ui_only(domain: &'static str, name: &'static str) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        policy: CommandPolicy::UiOnly,
        schema: empty_object_schema,
    }
}

pub(super) const fn str_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub(super) const fn default_policy_for(name: &str) -> CommandPolicy {
    const READ_COMMANDS: &[&str] = &[
        "list_workspace_dir",
        "workspace_git_status",
        "read_workspace_file",
        "get_task_card",
        "list_task_cards",
        "list_pending_decisions",
        "list_item_artifacts",
        "find_symbol",
        "list_agent_pauses",
        "list_interrupted_runs",
        "request_target",
        "list_queued_requests",
        "ask_btw",
        "check_connection",
        "agent_console",
        "list_projects",
        "list_project_files",
        "get_economy_level",
        "get_economy_config",
        "get_advisor_config",
        "list_mcp_catalog",
        "list_mcp_connections",
        "ask_advisor",
        "get_routing_table",
        "get_execution_mode",
        "get_command_allowlist",
        "inspect_folder",
        "inspect_github_repo",
        "load_history",
        "load_history_page",
        "load_thread_summaries",
        "list_permission_rules",
        "list_permission_results",
        "list_answered_decisions",
        "list_channels",
        "list_inbox_acks",
        "list_unread",
        "list_global_active_threads",
        "list_backlog",
        "list_git_refs",
        "card_workspace_options",
        "list_github_items",
        "fetch_github_item",
        "list_tracker_issues",
        "get_project_card_settings",
        "list_archived_backlog_items",
        "list_sprints",
        "list_artifact_kinds",
        "list_artifacts",
        "get_artifact",
        "list_artifact_groups",
        "list_artifact_versions",
        "prototype_read_layers",
        "prototype_find_layers",
        "prototype_inspect_frame",
        "prototype_turns",
        "read_attachment_preview",
        "list_agents",
        "get_agent_sections",
        "available_providers",
        "list_temporary_overrides",
        "role_list",
        "get_orchestration",
        "list_agent_activity",
        "queue_metrics",
        "list_agent_copies",
        "list_orch_events",
        "list_turn_checkpoints",
        "preview_turn_checkpoint",
        "diff_turn_checkpoints",
        "get_card_diff",
        "check_card_pr",
        "get_card_git_status",
        "get_turn_plan",
        "list_providers",
        "check_provider_status",
        "get_active_llm",
        "discover_provider_models",
        "build_setup_prompt",
        "get_provider_login_state",
        "list_provider_env",
        "db_problem",
        "get_settings",
        "get_plan_usage",
        "refresh_plan_usage",
        "get_usage_analytics",
        "global_search",
        "command_search",
        "history_search",
        "history_read",
        "list_turn_work_steps",
        "web_search",
        "firecrawl",
        "get_firecrawl_status",
        "read_tweet",
        "whisper_status",
        "transcribe_audio",
        "list_learning_suggestions",
        "list_project_memories",
        "get_context_graph",
        "memory_graph_query",
        "search_workspace_files",
    ];
    let mut i = 0;
    while i < READ_COMMANDS.len() {
        if str_eq(name, READ_COMMANDS[i]) {
            return CommandPolicy::Read;
        }
        i += 1;
    }
    CommandPolicy::ProjectWrite
}

pub(super) fn is_project_scoped(name: &str) -> bool {
    matches!(
        name,
        "send_request"
            | "list_pending_decisions"
            | "get_task_card"
            | "list_task_cards"
            | "pause_task_run"
            | "resume_task_run"
            | "set_stage_review_gate"
            | "list_item_artifacts"
            | "set_permission_level"
            | "delete_permission_rule"
            | "ask_advisor"
            | "set_advisor_config"
            | "read_attachment_preview"
            | "transcribe_audio"
            | "list_workspace_dir"
            | "workspace_git_status"
            | "git_checkout_branch"
            | "search_workspace_files"
            | "read_workspace_file"
            | "find_symbol"
            | "write_workspace_file"
            | "delete_workspace_file"
            | "set_agent_paused"
            | "stop_agent_turn"
            | "request_target"
            | "enqueue_queued_request"
            | "ask_btw"
            | "agent_console"
            | "clear_conversation"
            | "load_history"
            | "load_history_page"
            | "load_thread_summaries"
            | "list_permission_rules"
            | "list_permission_results"
            | "list_answered_decisions"
            | "get_execution_mode"
            | "set_step_model"
            | "list_channels"
            | "ack_inbox_item"
            | "list_inbox_acks"
            | "list_unread"
            | "list_global_active_threads"
            | "create_channel"
            | "update_channel"
            | "delete_channel"
            | "post_call_recap"
            | "list_backlog"
            | "save_backlog_item"
            | "create_backlog_item"
            | "create_request_from_proposal"
            | "move_backlog_item"
            | "reorder_backlog_column"
            | "set_item_priority"
            | "set_item_effort"
            | "set_item_execution_style"
            | "return_task"
            | "stop_task_run"
            | "save_item_plan"
            | "add_backlog_label"
            | "remove_backlog_label"
            | "link_git_ref"
            | "unlink_git_ref"
            | "list_git_refs"
            | "card_workspace_options"
            | "list_github_items"
            | "fetch_github_item"
            | "list_tracker_issues"
            | "import_tracker_issues"
            | "get_project_card_settings"
            | "set_project_card_settings"
            | "prepare_item_workspace"
            | "set_item_workspace_mode"
            | "set_backlog_responsible"
            | "archive_backlog_item"
            | "duplicate_backlog_item"
            | "restore_backlog_item"
            | "list_archived_backlog_items"
            | "delete_backlog_item"
            | "list_sprints"
            | "create_sprint"
            | "update_sprint"
            | "close_sprint"
            | "delete_sprint"
            | "set_item_sprint"
            | "list_artifacts"
            | "get_artifact"
            | "create_artifact"
            | "update_artifact"
            | "delete_artifact"
            | "set_artifact_check"
            | "set_artifact_criterion"
            | "list_artifact_groups"
            | "create_artifact_group"
            | "update_artifact_group"
            | "delete_artifact_group"
            | "assign_artifacts_group"
            | "list_artifact_versions"
            | "save_artifact_version"
            | "restore_artifact_version"
            | "duplicate_artifact"
            | "import_artifact_link"
            | "refresh_artifact_link"
            | "triage_artifact"
            | "prototype_read_layers"
            | "prototype_find_layers"
            | "prototype_edit_layers"
            | "prototype_put_frame"
            | "prototype_delete_frame"
            | "prototype_patch_frame"
            | "prototype_undo_turn"
            | "prototype_turns"
            | "prototype_comment"
            | "prototype_put_asset"
            | "prototype_export"
            | "prototype_inspect_frame"
            | "list_project_files"
            | "update_item_plan"
            | "import_plan"
            | "save_attachment_files"
            | "discard_attachment"
            | "list_agent_copies"
            | "list_orch_events"
            | "list_turn_checkpoints"
            | "create_turn_checkpoint"
            | "preview_turn_checkpoint"
            | "diff_turn_checkpoints"
            | "restore_turn_checkpoint"
            | "restore_checkpoint"
            | "run_project_checks"
            | "get_card_diff"
            | "return_card_with_comments"
            | "accept_card_review"
            | "open_card_pr"
            | "check_card_pr"
            | "get_card_git_status"
            | "get_turn_plan"
            | "get_usage_analytics"
            | "global_search"
            | "history_search"
            | "history_read"
            | "list_turn_work_steps"
            | "web_search"
            | "firecrawl"
            | "run_memory_review"
            | "list_learning_suggestions"
            | "list_project_memories"
            | "save_project_memory"
            | "get_context_graph"
            | "memory_graph_query"
            | "memory_graph_save"
    )
}
