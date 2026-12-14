use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::events::Agent;
use crate::i18n::{command_field, format, locale_from_app, text, Locale};
use crate::orchestrator::command_consent;
use crate::projects::ProjectError;
use crate::state::AppState;

use super::{
    advisor, agents, artifacts, attachments, backlog, card_workspace, channels, command_search, delivery, economy,
    execution_mode, firecrawl, history, learning, mcp_connections, orchestration, projects,
    providers, pty, roles, routing, search, settings, sprints, task_card, team, transcription,
    turn_plan, tweet, usage, usage_analytics, web_search, workspace_tree,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandPolicy {
    Read,
    ProjectWrite,
    ConfirmByUser,
    UserOnly,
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

pub(crate) const APP_PREFIX: &str = "app:";

fn ui_only_error(locale: Locale) -> &'static str {
    text(locale, "dispatcher.errors.uiOnly")
}

fn user_only_error(locale: Locale) -> &'static str {
    text(locale, "dispatcher.errors.userOnly")
}

const fn exposed(domain: &'static str, name: &'static str, schema: fn(Locale) -> Value) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        policy: default_policy_for(name),
        schema,
    }
}

const fn user_only(domain: &'static str, name: &'static str, schema: fn(Locale) -> Value) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        policy: CommandPolicy::UserOnly,
        schema,
    }
}

const fn confirm_by_user(domain: &'static str, name: &'static str, schema: fn(Locale) -> Value) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        policy: CommandPolicy::ConfirmByUser,
        schema,
    }
}

const fn ui_only(domain: &'static str, name: &'static str) -> CommandMeta {
    CommandMeta {
        domain,
        name,
        policy: CommandPolicy::UiOnly,
        schema: empty_object_schema,
    }
}

const fn str_eq(a: &str, b: &str) -> bool {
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

const fn default_policy_for(name: &str) -> CommandPolicy {
    const READ_COMMANDS: &[&str] = &[
        "cli_problem",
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
        "inspect_folder",
        "inspect_github_repo",
        "load_history",
        "load_history_page",
        "load_thread_summaries",
        "list_permission_rules",
        "list_channels",
        "list_backlog",
        "list_git_refs",
        "card_workspace_options",
        "list_github_items",
        "fetch_github_item",
        "list_archived_backlog_items",
        "list_sprints",
        "list_artifact_kinds",
        "list_artifacts",
        "get_artifact",
        "list_artifact_groups",
        "read_attachment_preview",
        "list_agents",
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

fn is_project_scoped(name: &str) -> bool {
    matches!(
        name,
        "send_request"
            | "list_workspace_dir"
            | "workspace_git_status"
            | "read_workspace_file"
            | "write_workspace_file"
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
            | "get_execution_mode"
            | "set_step_model"
            | "list_channels"
            | "create_channel"
            | "update_channel"
            | "delete_channel"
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
            | "set_item_workspace_mode"
            | "set_backlog_responsible"
            | "archive_backlog_item"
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

mod schemas;
use schemas::*;

const COMMANDS: &[CommandMeta] = &[
    exposed("team", "cli_problem", empty_object_schema),
    exposed("team", "recheck_cli", empty_object_schema),
    exposed("team", "send_request", empty_object_schema),
    user_only("team", "answer_permission", empty_object_schema),
    user_only("team", "answer_decision", empty_object_schema),
    user_only("team", "dismiss_decision", schema_dismiss_decision),
    exposed("team", "list_agent_pauses", empty_object_schema),
    exposed("team", "list_interrupted_runs", empty_object_schema),
    exposed("team", "resume_interrupted_run", empty_object_schema),
    exposed("team", "discard_interrupted_run", empty_object_schema),
    exposed("team", "set_agent_paused", empty_object_schema),
    exposed("team", "stop_agent_turn", schema_stop_agent_turn),
    exposed("team", "request_target", empty_object_schema),
    exposed("team", "list_queued_requests", empty_object_schema),
    exposed("team", "enqueue_queued_request", empty_object_schema),
    exposed("team", "ask_btw", schema_ask_btw),
    exposed("team", "update_queued_request", empty_object_schema),
    exposed("team", "move_queued_request", empty_object_schema),
    exposed("team", "remove_queued_request", empty_object_schema),
    exposed("team", "check_connection", empty_object_schema),
    exposed("team", "agent_console", empty_object_schema),
    exposed("projects", "list_projects", empty_object_schema),
    exposed("projects", "list_project_files", schema_list_project_files),
    user_only("projects", "select_project", empty_object_schema),
    ui_only("projects", "pick_folder"),
    ui_only("permissions", "set_execution_mode"),
    exposed("usage", "get_economy_level", empty_object_schema),
    exposed("usage", "get_economy_config", empty_object_schema),
    exposed("usage", "set_economy_config", schema_set_economy_config),
    exposed("usage", "set_economy_level", schema_set_economy_level),
    exposed("usage", "get_advisor_config", empty_object_schema),
    exposed("providers", "list_mcp_catalog", empty_object_schema),
    exposed("providers", "list_mcp_connections", empty_object_schema),
    exposed("providers", "configure_connector", schema_configure_connector),
    ui_only("providers", "save_mcp_connection"),
    ui_only("providers", "remove_mcp_connection"),
    ui_only("providers", "set_mcp_project_enabled"),
    ui_only("providers", "test_mcp_connection"),
    ui_only("providers", "import_mcp_json"),
    exposed("usage", "set_advisor_config", schema_set_advisor_config),
    exposed("usage", "ask_advisor", schema_ask_advisor),
    exposed("usage", "get_routing_table", empty_object_schema),
    exposed("usage", "set_routing_table", schema_set_routing_table),
    exposed("usage", "set_step_model", schema_set_step_model),
    exposed("permissions", "get_execution_mode", schema_project_id),
    exposed("projects", "inspect_folder", empty_object_schema),
    exposed("projects", "inspect_github_repo", empty_object_schema),
    user_only("projects", "create_project", empty_object_schema),
    user_only("projects", "update_project", empty_object_schema),
    user_only("projects", "delete_project", empty_object_schema),
    user_only("projects", "pin_project", empty_object_schema),
    confirm_by_user("projects", "clear_conversation", empty_object_schema),
    exposed("projects", "load_history", empty_object_schema),
    exposed("projects", "load_history_page", empty_object_schema),
    exposed("projects", "load_thread_summaries", schema_project_id),
    user_only("projects", "set_permission_level", empty_object_schema),
    exposed("projects", "list_permission_rules", empty_object_schema),
    user_only("projects", "delete_permission_rule", empty_object_schema),
    exposed("channels", "list_channels", schema_project_id),
    exposed("channels", "create_channel", schema_create_channel),
    exposed("channels", "update_channel", schema_update_channel),
    confirm_by_user("channels", "delete_channel", schema_delete_channel),
    exposed("backlog", "list_backlog", empty_object_schema),
    exposed("backlog", "save_backlog_item", empty_object_schema),
    exposed("backlog", "create_backlog_item", schema_create_backlog_item),
    exposed("backlog", "create_request_from_proposal", empty_object_schema),
    exposed("backlog", "move_backlog_item", empty_object_schema),
    exposed("backlog", "reorder_backlog_column", empty_object_schema),
    exposed("backlog", "set_item_priority", empty_object_schema),
    exposed("backlog", "set_item_effort", empty_object_schema),
    exposed("backlog", "set_item_execution_style", empty_object_schema),
    exposed("tasks", "get_task_card", schema_task_card),
    exposed("tasks", "list_task_cards", schema_task_run),
    exposed("tasks", "pause_task_run", schema_task_run),
    exposed("tasks", "resume_task_run", schema_task_run),
    exposed("tasks", "set_stage_review_gate", schema_stage_review_gate),
    exposed("tasks", "list_pending_decisions", schema_optional_project_id),
    exposed("tasks", "list_item_artifacts", schema_task_card),
    exposed("backlog", "return_task", empty_object_schema),
    exposed("backlog", "stop_task_run", empty_object_schema),
    exposed("backlog", "save_item_plan", schema_save_item_plan),
    exposed("backlog", "add_backlog_label", empty_object_schema),
    exposed("backlog", "remove_backlog_label", empty_object_schema),
    exposed("backlog", "link_git_ref", schema_link_git_ref),
    exposed("backlog", "unlink_git_ref", schema_unlink_git_ref),
    exposed("backlog", "list_git_refs", schema_list_git_refs),
    exposed("backlog", "card_workspace_options", schema_project_id),
    exposed("backlog", "list_github_items", schema_list_github_items),
    exposed("backlog", "fetch_github_item", schema_fetch_github_item),
    exposed("backlog", "set_item_workspace_mode", schema_set_item_workspace_mode),
    exposed("backlog", "set_backlog_responsible", empty_object_schema),
    exposed("backlog", "archive_backlog_item", empty_object_schema),
    exposed("backlog", "restore_backlog_item", empty_object_schema),
    exposed("backlog", "list_archived_backlog_items", schema_project_id),
    confirm_by_user("backlog", "delete_backlog_item", empty_object_schema),
    exposed("backlog", "list_sprints", schema_project_id),
    exposed("backlog", "create_sprint", schema_create_sprint),
    exposed("backlog", "update_sprint", schema_update_sprint),
    exposed("backlog", "close_sprint", schema_close_sprint),
    confirm_by_user("backlog", "delete_sprint", schema_delete_sprint),
    exposed("backlog", "set_item_sprint", schema_set_item_sprint),
    exposed("artifacts", "list_artifact_kinds", empty_object_schema),
    exposed("artifacts", "list_artifacts", schema_project_id),
    exposed("artifacts", "get_artifact", schema_artifact_ref),
    exposed("artifacts", "create_artifact", schema_artifact_create),
    exposed("artifacts", "update_artifact", schema_artifact_update),
    confirm_by_user("artifacts", "delete_artifact", schema_artifact_ref),
    exposed("artifacts", "set_artifact_check", schema_artifact_check),
    exposed("artifacts", "set_artifact_criterion", schema_set_artifact_criterion),
    exposed("artifacts", "list_artifact_groups", schema_project_id),
    exposed("artifacts", "create_artifact_group", schema_artifact_group_create),
    exposed("artifacts", "update_artifact_group", schema_artifact_group_update),
    confirm_by_user("artifacts", "delete_artifact_group", schema_artifact_ref),
    exposed("artifacts", "assign_artifacts_group", schema_assign_artifacts_group),
    exposed("artifacts", "update_item_plan", schema_update_item_plan),
    exposed("artifacts", "import_plan", schema_import_plan),
    ui_only("artifacts", "save_plan_markdown"),
    ui_only("artifacts", "pick_plan_file"),
    ui_only("artifacts", "pick_artifact_file"),
    ui_only("artifacts", "open_artifact_file"),
    ui_only("artifacts", "reveal_artifact_file"),
    ui_only("attachments", "pick_attachment_files"),
    exposed("attachments", "save_attachment_files", empty_object_schema),
    ui_only("attachments", "save_attachment_bytes"),
    exposed("attachments", "discard_attachment", empty_object_schema),
    exposed("attachments", "read_attachment_preview", schema_read_attachment_preview),
    exposed("agents", "list_agents", empty_object_schema),
    exposed("agents", "available_providers", empty_object_schema),
    confirm_by_user("agents", "create_agent", schema_draft),
    confirm_by_user("agents", "update_agent", schema_id_draft),
    confirm_by_user("agents", "delete_agent", schema_id),
    confirm_by_user("agents", "set_agent_instructions", schema_set_agent_instructions),
    exposed("agents", "list_temporary_overrides", empty_object_schema),
    exposed("agents", "set_temporary_override", schema_set_temporary_override),
    exposed("agents", "clear_temporary_override", schema_agent),
    exposed("agents", "clear_all_temporary_overrides", empty_object_schema),
    confirm_by_user("agents", "update_builtin_llm", schema_update_builtin_llm),
    exposed("roles", "role_list", empty_object_schema),
    exposed("roles", "role_create", schema_role_create),
    exposed("roles", "role_update", schema_id_edit),
    user_only("roles", "role_delete", schema_id),
    exposed("orchestration", "get_orchestration", empty_object_schema),
    exposed("orchestration", "save_layer", schema_draft),
    user_only("orchestration", "delete_layer", schema_id),
    exposed("orchestration", "reorder_layers", schema_reorder_layers),
    exposed("orchestration", "save_team", schema_save_team),
    user_only("orchestration", "delete_team", schema_id),
    exposed("orchestration", "place_agent", schema_draft),
    exposed("orchestration", "unplace_agent", schema_unplace_agent),
    exposed("orchestration", "save_team_flow", schema_save_team_flow),
    exposed("orchestration", "set_final_validation", schema_set_final_validation),
    exposed("orchestration", "set_judge_full_flow", schema_set_judge_full_flow),
    exposed("orchestration", "save_orchestration_settings", schema_save_orchestration_settings),
    exposed("orchestration", "list_agent_activity", empty_object_schema),
    exposed("orchestration", "queue_metrics", empty_object_schema),
    exposed("orchestration", "list_agent_copies", schema_project_id),
    exposed("orchestration", "list_orch_events", schema_project_id),
    exposed("orchestration", "list_turn_checkpoints", schema_project_id),
    exposed("orchestration", "create_turn_checkpoint", empty_object_schema),
    exposed("orchestration", "preview_turn_checkpoint", empty_object_schema),
    exposed("orchestration", "diff_turn_checkpoints", empty_object_schema),
    confirm_by_user("orchestration", "restore_turn_checkpoint", empty_object_schema),
    confirm_by_user("orchestration", "restore_checkpoint", empty_object_schema),
    exposed("orchestration", "run_project_checks", schema_project_id),
    exposed("orchestration", "get_card_diff", schema_project_id),
    exposed("orchestration", "return_card_with_comments", empty_object_schema),
    exposed("orchestration", "accept_card_review", empty_object_schema),
    exposed("orchestration", "open_card_pr", empty_object_schema),
    exposed("orchestration", "check_card_pr", schema_project_id),
    exposed("orchestration", "get_card_git_status", schema_project_id),
    exposed("orchestration", "get_turn_plan", schema_get_turn_plan),
    exposed("providers", "list_providers", empty_object_schema),
    exposed("providers", "check_provider_status", schema_optional_id),
    exposed("providers", "get_active_llm", empty_object_schema),
    user_only("providers", "set_active_llm", schema_set_active_llm),
    user_only("providers", "set_provider_enabled", schema_set_provider_enabled),
    user_only("providers", "save_provider", schema_save_provider),
    user_only("providers", "delete_provider", schema_id),
    exposed("providers", "discover_provider_models", schema_id),
    user_only("providers", "inspect_cli", schema_inspect_cli),
    exposed("providers", "build_setup_prompt", empty_object_schema),
    user_only("providers", "test_provider_config", schema_test_provider_config),
    user_only("providers", "auto_configure_provider", empty_object_schema),
    user_only("providers", "start_provider_login", empty_object_schema),
    exposed("providers", "get_provider_login_state", schema_id),
    user_only("providers", "submit_provider_login_code", empty_object_schema),
    user_only("providers", "cancel_provider_login", schema_id),
    user_only("providers", "logout_provider", schema_id),
    exposed("providers", "list_provider_env", schema_id),
    user_only("providers", "set_provider_env", empty_object_schema),
    user_only("providers", "delete_provider_env", empty_object_schema),
    exposed("settings", "db_problem", empty_object_schema),
    user_only("settings", "erase_all_data", schema_erase_all_data),
    exposed("settings", "get_settings", empty_object_schema),
    user_only("settings", "set_setting", schema_set_setting),
    ui_only("window", "hide_main_window"),
    ui_only("window", "quit_app"),
    exposed("workspace", "list_workspace_dir", empty_object_schema),
    exposed("workspace", "workspace_git_status", empty_object_schema),
    exposed("workspace", "read_workspace_file", empty_object_schema),
    exposed("workspace", "write_workspace_file", empty_object_schema),
    ui_only("workspace", "open_workspace_file"),
    ui_only("workspace", "reveal_workspace_file"),
    exposed("usage", "get_plan_usage", schema_plan_usage),
    exposed("usage", "refresh_plan_usage", schema_plan_usage),
    exposed("analytics", "get_usage_analytics", schema_get_usage_analytics),
    exposed("search", "global_search", schema_global_search),
    exposed("search", "command_search", schema_command_search),
    exposed("search", "history_search", schema_history_search),
    exposed("search", "history_read", schema_history_read),
    exposed("search", "list_turn_work_steps", schema_list_turn_work_steps),
    exposed("search", "web_search", schema_web_search),
    exposed("search", "firecrawl", schema_firecrawl),
    exposed("search", "get_firecrawl_status", empty_object_schema),
    exposed("search", "read_tweet", schema_read_tweet),
    ui_only("search", "save_firecrawl_settings"),
    exposed("transcription", "whisper_status", empty_object_schema),
    exposed("transcription", "transcribe_audio", empty_object_schema),
    user_only("transcription", "whisper_download", empty_object_schema),
    user_only("transcription", "whisper_delete_model", empty_object_schema),
    exposed("learning", "run_memory_review", schema_run_memory_review),
    exposed("learning", "list_learning_suggestions", schema_list_learning_suggestions),
    exposed("learning", "apply_learning_suggestion", schema_apply_learning_suggestion),
    exposed("learning", "dismiss_learning_suggestion", schema_id),
    exposed("learning", "list_project_memories", schema_project_id),
    exposed("learning", "save_project_memory", empty_object_schema),
    exposed("learning", "get_context_graph", schema_project_id),
    exposed("learning", "memory_graph_query", empty_object_schema),
    exposed("learning", "memory_graph_save", empty_object_schema),
    user_only("pty", "pty_spawn", empty_object_schema),
    user_only("pty", "pty_list", empty_object_schema),
    user_only("pty", "pty_load_workspace", empty_object_schema),
    user_only("pty", "pty_restore_workspace", empty_object_schema),
    user_only("pty", "pty_resume", empty_object_schema),
    user_only("pty", "pty_save_workspace_state", empty_object_schema),
    user_only("pty", "pty_set_session_title", empty_object_schema),
    user_only("pty", "pty_write", empty_object_schema),
    user_only("pty", "pty_resize", empty_object_schema),
    user_only("pty", "pty_kill", empty_object_schema),
];

#[derive(Deserialize, Default)]
struct ConfirmArgs {
    #[serde(default)]
    confirm: bool,
}

enum DispatchError {
    Parse(serde_json::Error),
    Message(String),
    UnknownCommand(String),
}

impl DispatchError {
    fn localized(self, locale: Locale) -> String {
        match self {
            DispatchError::Parse(error) => format(
                locale,
                "dispatcher.errors.invalidArgs",
                &[("error", &error.to_string())],
            ),
            DispatchError::Message(message) => message,
            DispatchError::UnknownCommand(name) => {
                format(locale, "dispatcher.errors.unknownCommand", &[("name", &name)])
            }
        }
    }
}

pub(super) fn catalog() -> &'static [CommandMeta] {
    COMMANDS
}

// Sem chamador interno: o protocolo MCP usa a versão filtrada; mantida como API sem filtro.
#[cfg_attr(not(test), allow(dead_code))] // usado só nos testes
pub fn list_commands() -> Vec<Value> {
    list_commands_for_locale(None, Locale::PtBr)
}

pub fn command_domain(name: &str) -> Option<&'static str> {
    COMMANDS
        .iter()
        .find(|command| command.name == name)
        .map(|command| command.domain)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn list_commands_filtered(domain: Option<&str>) -> Vec<Value> {
    list_commands_for_locale(domain, Locale::PtBr)
}

pub fn list_commands_for_locale(domain: Option<&str>, locale: Locale) -> Vec<Value> {
    COMMANDS
        .iter()
        .filter(|command| command.policy.is_agent_callable())
        .filter(|command| domain.is_none_or(|domain| command.domain == domain))
        .map(|command| {
            json!({
                "name": command.name,
                "domain": command.domain,
                "description": command.description(locale),
                "when_to_use": command.when_to_use(locale),
                "inputSchema": (command.schema)(locale),
            })
        })
        .collect()
}

// `caller` None é a interface do usuário, com permissão global; agentes passam o próprio id.
#[cfg_attr(not(test), allow(dead_code))]
pub async fn dispatch(
    app: &AppHandle,
    caller: Option<&Agent>,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, String>> {
    dispatch_for_project(app, caller, None, name, arguments).await
}

// Variante usada pelo servidor MCP para impor o `project_id` vinculado ao token do agente chamador.
pub async fn dispatch_for_project(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    name: &str,
    mut arguments: Value,
) -> Option<Result<Value, String>> {
    let locale = locale_from_app(app);
    let canonical = name.strip_prefix(APP_PREFIX).unwrap_or(name);
    let command = COMMANDS.iter().find(|command| command.name == canonical)?;
    if command.policy == CommandPolicy::UiOnly {
        return Some(Err(ui_only_error(locale).to_string()));
    }
    if caller.is_some() && command.policy == CommandPolicy::UserOnly {
        return Some(Err(user_only_error(locale).to_string()));
    }
    if let Err(error) = enforce_project_binding(command, bound_project_id, &mut arguments, locale) {
        return Some(Err(error));
    }
    if let Some(agent) = caller {
        if command.policy == CommandPolicy::ConfirmByUser {
            let project_id = bound_project_id
                .or_else(|| arguments.get("projectId").and_then(Value::as_i64))
                .unwrap_or(0);
            let is_bypass = app.state::<AppState>().permissions.mode(project_id)
                == crate::permissions::ExecutionMode::Bypass;
            if !is_bypass {
                let outcome = command_consent::request_confirmation(
                    app,
                    &app.state::<AppState>(),
                    agent,
                    project_id,
                    canonical,
                    arguments,
                )
                .map(|decision_id| {
                    json!({
                        "status": "awaiting_user_confirmation",
                        "decisionId": decision_id,
                        "command": canonical,
                        "message": text(locale, "dispatcher.errors.confirmPending"),
                    })
                })
                .map_err(|error| error.to_string());
                return Some(outcome);
            }
        }
    }
    Some(run(app, caller, bound_project_id, canonical, arguments).await)
}

pub(crate) async fn run_approved(
    app: &AppHandle,
    project_id: i64,
    name: &str,
    arguments: Value,
) -> Result<Value, String> {
    run(app, None, Some(project_id), name, arguments).await
}

fn cross_project_error(locale: Locale, command_name: &str, bound: i64, pid: i64) -> String {
    format(
        locale,
        "dispatcher.errors.crossProject",
        &[
            ("command", command_name),
            ("bound", &bound.to_string()),
            ("pid", &pid.to_string()),
        ],
    )
}

fn enforce_project_binding(
    command: &CommandMeta,
    bound_project_id: Option<i64>,
    arguments: &mut Value,
    locale: Locale,
) -> Result<(), String> {
    let Some(bound) = bound_project_id else {
        return Ok(());
    };
    if arguments.is_null() {
        *arguments = json!({});
    }
    let Some(obj) = arguments.as_object_mut() else {
        return Ok(());
    };
    if let Some(pid) = obj.get("projectId").and_then(Value::as_i64) {
        if pid != bound {
            return Err(cross_project_error(locale, command.name, bound, pid));
        }
    } else if is_project_scoped(command.name) {
        obj.insert("projectId".into(), json!(bound));
    }
    if command.domain == "projects" {
        if let Some(pid) = obj.get("id").and_then(Value::as_i64) {
            if pid != bound {
                return Err(cross_project_error(locale, command.name, bound, pid));
            }
        }
    }
    Ok(())
}

fn parse_args<T: DeserializeOwned>(arguments: Value) -> Result<T, DispatchError> {
    let normalized = if arguments.is_null() {
        json!({})
    } else {
        arguments
    };
    serde_json::from_value(normalized).map_err(DispatchError::Parse)
}

fn json_ok<T: Serialize>(value: T) -> Result<Value, DispatchError> {
    serde_json::to_value(value).map_err(|error| DispatchError::Message(error.to_string()))
}

fn json_result<T: Serialize, E: ToString>(result: Result<T, E>) -> Result<Value, DispatchError> {
    result
        .map_err(|error| DispatchError::Message(error.to_string()))
        .and_then(json_ok)
}

fn json_project_result<T: Serialize>(result: Result<T, ProjectError>) -> Result<Value, DispatchError> {
    json_result(result.map_err(|error| error.message().to_string()))
}

async fn run(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    name: &str,
    arguments: Value,
) -> Result<Value, String> {
    let locale = locale_from_app(app);
    run_inner(app, caller, bound_project_id, name, arguments)
        .await
        .map_err(|error| error.localized(locale))
}

async fn run_inner(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    name: &str,
    arguments: Value,
) -> Result<Value, DispatchError> {
    match name {
        "cli_problem" => json_ok(team::cli_problem_exec(app)),
        "recheck_cli" => json_ok(team::recheck_cli_exec(app).await),
        "send_request" => json_result(team::send_request_exec(app, parse_args(arguments)?).await),
        "answer_permission" => {
            json_result(team::answer_permission_exec(app, parse_args(arguments)?))
        }
        "answer_decision" => {
            let args: team::AnswerDecisionArgs = parse_args(arguments)?;
            json_result(team::answer_decision_exec(app, args).await)
        }
        "dismiss_decision" => {
            json_result(team::dismiss_decision_exec(app, parse_args(arguments)?))
        }
        "list_agent_pauses" => json_result(team::list_agent_pauses_exec(app)),
        "list_interrupted_runs" => json_result(team::list_interrupted_runs_exec(app)),
        "resume_interrupted_run" => {
            json_result(team::resume_interrupted_run_exec(app, parse_args(arguments)?).await)
        }
        "discard_interrupted_run" => json_result(team::discard_interrupted_run_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_agent_paused" => json_result(team::set_agent_paused_exec(app, parse_args(arguments)?)),
        "stop_agent_turn" => json_result(team::stop_agent_turn_exec(app, parse_args(arguments)?).await),
        "list_queued_requests" => json_result(team::list_queued_requests_exec(app)),
        "request_target" => json_result(team::request_target_exec(app, parse_args(arguments)?)),
        "enqueue_queued_request" => json_result(team::enqueue_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "ask_btw" => json_result(team::ask_btw_exec(app, parse_args(arguments)?).await),
        "update_queued_request" => json_result(team::update_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "move_queued_request" => json_result(team::move_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "remove_queued_request" => json_result(team::remove_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "check_connection" => json_ok(team::check_connection_exec().await),
        "agent_console" => json_ok(team::agent_console_exec(app, parse_args(arguments)?)),

        "list_projects" => json_result(projects::list_projects_exec(app)),
        "list_project_files" => {
            json_result(projects::list_project_files_exec(app, parse_args(arguments)?))
        }
        "select_project" => json_result(projects::select_project_exec(app, parse_args(arguments)?)),
        "inspect_folder" => {
            json_project_result(projects::inspect_folder_exec(parse_args(arguments)?).await)
        }
        "inspect_github_repo" => {
            json_project_result(projects::inspect_github_repo_exec(parse_args(arguments)?).await)
        }
        "create_project" => {
            json_project_result(projects::create_project_exec(app, parse_args(arguments)?).await)
        }
        "update_project" => {
            json_project_result(projects::update_project_exec(app, parse_args(arguments)?))
        }
        "delete_project" => {
            json_project_result(projects::delete_project_exec(app, parse_args(arguments)?).await)
        }
        "pin_project" => {
            json_project_result(projects::pin_project_exec(app, parse_args(arguments)?))
        }
        "clear_conversation" => {
            json_result(projects::clear_conversation_exec(app, parse_args(arguments)?).await)
        }
        "load_history" => json_result(projects::load_history_exec(app, parse_args(arguments)?)),
        "load_history_page" => json_result(projects::load_history_page_exec(
            app,
            parse_args(arguments)?,
        )),
        "load_thread_summaries" => json_result(projects::load_thread_summaries_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_permission_level" => {
            json_result(projects::set_permission_level_exec(app, parse_args(arguments)?).await)
        }
        "ask_advisor" => json_result(
            advisor::ask_advisor_exec(app, caller, bound_project_id, parse_args(arguments)?).await,
        ),
        "list_mcp_catalog" => json_result(Ok::<_, String>(mcp_connections::list_mcp_catalog_exec())),
        "list_mcp_connections" => json_result(mcp_connections::list_mcp_connections_exec(app)),
        "configure_connector" => json_result(
            mcp_connections::configure_connector_exec(
                app,
                caller.cloned(),
                bound_project_id,
                parse_args(arguments)?,
            )
            .await,
        ),
        "get_advisor_config" => json_result(advisor::get_advisor_config_exec(app)),
        "set_advisor_config" => {
            json_result(advisor::set_advisor_config_exec(app, parse_args(arguments)?))
        }
        "get_routing_table" => json_result(routing::get_routing_table_exec(app)),
        "set_routing_table" => {
            json_result(routing::set_routing_table_exec(app, parse_args(arguments)?))
        }
        "set_step_model" => json_result(routing::set_step_model_exec(app, parse_args(arguments)?)),
        "get_economy_config" => json_result(Ok::<_, String>(economy::get_economy_config_exec(app))),
        "set_economy_config" => {
            json_result(economy::set_economy_config_exec(app, parse_args(arguments)?))
        }
        "get_economy_level" => json_result(economy::get_economy_level_exec(app)),
        "set_economy_level" => {
            json_result(economy::set_economy_level_exec(app, parse_args(arguments)?))
        }
        "get_execution_mode" => {
            json_result(execution_mode::get_execution_mode_exec(app, parse_args(arguments)?))
        }
        "list_permission_rules" => json_result(projects::list_permission_rules_exec(
            app,
            parse_args(arguments)?,
        )),
        "delete_permission_rule" => json_result(projects::delete_permission_rule_exec(
            app,
            parse_args(arguments)?,
        )),

        "list_channels" => json_result(channels::list_channels_exec(app, parse_args(arguments)?)),
        "create_channel" => json_result(channels::create_channel_exec(app, parse_args(arguments)?)),
        "update_channel" => json_result(channels::update_channel_exec(app, parse_args(arguments)?)),
        "delete_channel" => json_result(channels::delete_channel_exec(app, parse_args(arguments)?)),

        "list_backlog" => json_result(backlog::list_backlog_exec(app, parse_args(arguments)?)),
        "save_backlog_item" => {
            json_result(backlog::save_backlog_item_exec(app, parse_args(arguments)?))
        }
        "create_backlog_item" => json_result(
            backlog::create_backlog_item_exec(app, parse_args(arguments)?).await,
        ),
        "create_request_from_proposal" => json_result(backlog::create_request_from_proposal_exec(
            app,
            parse_args(arguments)?,
        )),
        "move_backlog_item" => {
            json_result(backlog::move_backlog_item_exec(app, parse_args(arguments)?))
        }
        "reorder_backlog_column" => json_result(backlog::reorder_backlog_column_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_item_priority" => json_result(backlog::set_item_priority_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_item_effort" => json_result(backlog::set_item_effort_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_item_execution_style" => json_result(backlog::set_item_execution_style_exec(
            app,
            parse_args(arguments)?,
        )),
        "return_task" => json_result(backlog::return_task_exec(app, parse_args(arguments)?).await),
        "get_task_card" => json_result(task_card::get_task_card_exec(app, parse_args(arguments)?)),
        "list_task_cards" => json_result(task_card::list_task_cards_exec(app, parse_args(arguments)?)),
        "pause_task_run" => json_result(task_card::pause_task_run_exec(app, parse_args(arguments)?)),
        "resume_task_run" => json_result(task_card::resume_task_run_exec(app, parse_args(arguments)?)),
        "set_stage_review_gate" => {
            json_result(task_card::set_stage_review_gate_exec(app, parse_args(arguments)?))
        }
        "list_pending_decisions" => {
            json_result(task_card::list_pending_decisions_exec(app, parse_args(arguments)?))
        }
        "list_item_artifacts" => json_result(task_card::list_item_artifacts_exec(app, parse_args(arguments)?)),
        "stop_task_run" => {
            json_result(backlog::stop_task_run_exec(app, parse_args(arguments)?).await)
        }
        "save_item_plan" => json_result(backlog::save_item_plan_exec(app, parse_args(arguments)?)),
        "add_backlog_label" => {
            json_result(backlog::add_backlog_label_exec(app, parse_args(arguments)?))
        }
        "remove_backlog_label" => json_result(backlog::remove_backlog_label_exec(
            app,
            parse_args(arguments)?,
        )),
        "link_git_ref" => json_result(backlog::link_git_ref_exec(app, parse_args(arguments)?)),
        "unlink_git_ref" => json_result(backlog::unlink_git_ref_exec(app, parse_args(arguments)?)),
        "list_git_refs" => {
            json_result(backlog::list_git_refs_exec(app, parse_args(arguments)?).await)
        }
        "card_workspace_options" => json_result(
            card_workspace::card_workspace_options_exec(app, parse_args(arguments)?).await,
        ),
        "list_github_items" => json_result(
            card_workspace::list_github_items_exec(app, parse_args(arguments)?).await,
        ),
        "fetch_github_item" => json_result(
            card_workspace::fetch_github_item_exec(app, parse_args(arguments)?).await,
        ),
        "set_item_workspace_mode" => json_result(card_workspace::set_item_workspace_mode_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_backlog_responsible" => json_result(backlog::set_backlog_responsible_exec(
            app,
            parse_args(arguments)?,
            caller,
        )),
        "archive_backlog_item" => json_result(backlog::archive_backlog_item_exec(
            app,
            parse_args(arguments)?,
        )),
        "restore_backlog_item" => json_result(backlog::restore_backlog_item_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_archived_backlog_items" => json_result(backlog::list_archived_backlog_items_exec(
            app,
            parse_args(arguments)?,
        )),
        "delete_backlog_item" => json_result(backlog::delete_backlog_item_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_sprints" => json_result(sprints::list_sprints_exec(app, parse_args(arguments)?)),
        "create_sprint" => json_result(sprints::create_sprint_exec(app, parse_args(arguments)?)),
        "update_sprint" => json_result(sprints::update_sprint_exec(app, parse_args(arguments)?)),
        "close_sprint" => json_result(sprints::close_sprint_exec(app, parse_args(arguments)?)),
        "delete_sprint" => json_result(sprints::delete_sprint_exec(app, parse_args(arguments)?)),
        "set_item_sprint" => json_result(sprints::set_item_sprint_exec(
            app,
            parse_args(arguments)?,
        )),

        "list_artifact_kinds" => json_ok(artifacts::list_artifact_kinds_exec()),
        "list_artifacts" => json_result(artifacts::list_artifacts_exec(app, parse_args(arguments)?)),
        "get_artifact" => json_result(artifacts::get_artifact_exec(app, parse_args(arguments)?)),
        "create_artifact" => json_result(artifacts::create_artifact_exec(app, parse_args(arguments)?)),
        "update_artifact" => json_result(artifacts::update_artifact_exec(app, parse_args(arguments)?)),
        "delete_artifact" => json_result(artifacts::delete_artifact_exec(app, parse_args(arguments)?)),
        "set_artifact_check" => {
            json_result(artifacts::set_artifact_check_exec(app, parse_args(arguments)?))
        }
        "update_item_plan" => {
            json_result(artifacts::update_item_plan_exec(app, parse_args(arguments)?))
        }
        "import_plan" => json_result(artifacts::import_plan_exec(app, parse_args(arguments)?)),
        "set_artifact_criterion" => {
            json_result(artifacts::set_artifact_criterion_exec(app, parse_args(arguments)?))
        }
        "list_artifact_groups" => {
            json_result(artifacts::list_artifact_groups_exec(app, parse_args(arguments)?))
        }
        "create_artifact_group" => {
            json_result(artifacts::create_artifact_group_exec(app, parse_args(arguments)?))
        }
        "update_artifact_group" => {
            json_result(artifacts::update_artifact_group_exec(app, parse_args(arguments)?))
        }
        "delete_artifact_group" => {
            json_result(artifacts::delete_artifact_group_exec(app, parse_args(arguments)?))
        }
        "assign_artifacts_group" => {
            json_result(artifacts::assign_artifacts_group_exec(app, parse_args(arguments)?))
        }

        "save_attachment_files" => {
            json_result(attachments::save_attachment_files_exec(app, parse_args(arguments)?).await)
        }
        "discard_attachment" => {
            json_result(attachments::discard_attachment_exec(app, parse_args(arguments)?).await)
        }
        "read_attachment_preview" => json_result(attachments::read_attachment_preview_exec(
            app,
            parse_args(arguments)?,
        )),

        "list_agents" => json_result(agents::list_agents_exec(app)),
        "available_providers" => json_ok(agents::available_providers_exec(app)),
        "create_agent" => json_result(agents::create_agent_exec(app, parse_args(arguments)?)),
        "update_agent" => json_result(agents::update_agent_exec(app, parse_args(arguments)?).await),
        "delete_agent" => json_result(agents::delete_agent_exec(app, parse_args(arguments)?).await),
        "set_agent_instructions" => {
            json_result(agents::set_agent_instructions_exec(app, parse_args(arguments)?).await)
        }
        "list_temporary_overrides" => json_ok(agents::list_temporary_overrides_exec(app)),
        "set_temporary_override" => {
            json_result(agents::set_temporary_override_exec(app, parse_args(arguments)?).await)
        }
        "clear_temporary_override" => {
            json_result(agents::clear_temporary_override_exec(app, parse_args(arguments)?).await)
        }
        "clear_all_temporary_overrides" => {
            json_result(agents::clear_all_temporary_overrides_exec(app).await)
        }
        "update_builtin_llm" => {
            json_result(agents::update_builtin_llm_exec(app, parse_args(arguments)?).await)
        }

        "role_list" => json_result(roles::role_list_exec(app)),
        "role_create" => json_result(roles::role_create_exec(app, parse_args(arguments)?)),
        "role_update" => json_result(roles::role_update_exec(app, parse_args(arguments)?)),
        "role_delete" => json_result(roles::role_delete_exec(app, parse_args(arguments)?)),

        "get_orchestration" => json_result(orchestration::get_orchestration_exec(app)),
        "save_layer" => json_result(orchestration::save_layer_exec(app, parse_args(arguments)?)),
        "delete_layer" => json_result(orchestration::delete_layer_exec(
            app,
            parse_args(arguments)?,
        )),
        "reorder_layers" => json_result(orchestration::reorder_layers_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_team" => json_result(orchestration::save_team_exec(app, parse_args(arguments)?)),
        "delete_team" => json_result(orchestration::delete_team_exec(app, parse_args(arguments)?)),
        "place_agent" => json_result(orchestration::place_agent_exec(app, parse_args(arguments)?)),
        "unplace_agent" => json_result(orchestration::unplace_agent_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_team_flow" => json_result(orchestration::save_team_flow_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_final_validation" => json_result(orchestration::set_final_validation_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_judge_full_flow" => json_result(orchestration::set_judge_full_flow_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_orchestration_settings" => json_result(
            orchestration::save_orchestration_settings_exec(app, parse_args(arguments)?),
        ),
        "list_agent_activity" => json_result(orchestration::list_agent_activity_exec(app)),
        "queue_metrics" => json_result(orchestration::queue_metrics_exec(app)),
        "list_agent_copies" => json_result(orchestration::list_agent_copies_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_orch_events" => json_result(delivery::list_orch_events_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_turn_checkpoints" => json_result(delivery::list_turn_checkpoints_exec(
            app,
            parse_args(arguments)?,
        )),
        "create_turn_checkpoint" => json_result(delivery::create_turn_checkpoint_exec(
            app,
            parse_args(arguments)?,
        )),
        "restore_turn_checkpoint" | "restore_checkpoint" => {
            json_result(delivery::restore_turn_checkpoint_exec(
                app,
                parse_args(arguments)?,
            ))
        }
        "preview_turn_checkpoint" => json_result(delivery::preview_turn_checkpoint_exec(
            app,
            parse_args(arguments)?,
        )),
        "diff_turn_checkpoints" => json_result(delivery::diff_turn_checkpoints_exec(
            app,
            parse_args(arguments)?,
        )),
        "run_project_checks" => json_result(delivery::run_project_checks_exec(
            app,
            parse_args(arguments)?,
        )),
        "get_card_diff" => json_result(delivery::get_card_diff_exec(app, parse_args(arguments)?)),
        "return_card_with_comments" => json_result(delivery::return_card_with_comments_exec(
            app,
            parse_args(arguments)?,
        )),
        "accept_card_review" => json_result(delivery::accept_card_review_exec(
            app,
            parse_args(arguments)?,
        )),
        "open_card_pr" => json_result(delivery::open_card_pr_exec(app, parse_args(arguments)?)),
        "check_card_pr" => json_result(delivery::check_card_pr_exec(app, parse_args(arguments)?)),
        "get_card_git_status" => json_result(delivery::get_card_git_status_exec(
            app,
            parse_args(arguments)?,
        )),
        "get_turn_plan" => json_result(turn_plan::get_turn_plan_exec(app, parse_args(arguments)?)),

        "list_providers" => json_result(providers::list_providers_exec(app)),
        "check_provider_status" => {
            json_result(providers::check_provider_status_exec(app, parse_args(arguments)?))
        }
        "get_active_llm" => json_result(providers::get_active_llm_exec(app)),
        "set_active_llm" => {
            json_result(providers::set_active_llm_exec(app, parse_args(arguments)?).await)
        }
        "set_provider_enabled" => {
            json_result(providers::set_provider_enabled_exec(app, parse_args(arguments)?))
        }
        "save_provider" => json_result(providers::save_provider_exec(app, parse_args(arguments)?)),
        "delete_provider" => {
            json_result(providers::delete_provider_exec(app, parse_args(arguments)?))
        }
        "discover_provider_models" => {
            json_result(providers::discover_provider_models_exec(app, parse_args(arguments)?).await)
        }
        "inspect_cli" => json_result(providers::inspect_cli_exec(parse_args(arguments)?).await),
        "build_setup_prompt" => json_ok(providers::build_setup_prompt_exec(parse_args(arguments)?)),
        "test_provider_config" => {
            json_result(providers::test_provider_config_exec(parse_args(arguments)?).await)
        }
        "auto_configure_provider" => {
            json_result(providers::auto_configure_provider_exec(app, parse_args(arguments)?).await)
        }
        "start_provider_login" => {
            json_result(providers::start_provider_login_exec(app, parse_args(arguments)?).await)
        }
        "get_provider_login_state" => {
            json_result(providers::get_provider_login_state_exec(app, parse_args(arguments)?))
        }
        "submit_provider_login_code" => {
            json_result(providers::submit_provider_login_code_exec(app, parse_args(arguments)?).await)
        }
        "cancel_provider_login" => {
            json_result(providers::cancel_provider_login_exec(app, parse_args(arguments)?))
        }
        "logout_provider" => {
            json_result(providers::logout_provider_exec(app, parse_args(arguments)?).await)
        }
        "list_provider_env" => {
            json_result(providers::list_provider_env_exec(app, parse_args(arguments)?))
        }
        "set_provider_env" => {
            json_result(providers::set_provider_env_exec(app, parse_args(arguments)?))
        }
        "delete_provider_env" => {
            json_result(providers::delete_provider_env_exec(app, parse_args(arguments)?))
        }

        "db_problem" => json_ok(settings::db_problem_exec(app)),
        "erase_all_data" => {
            let args: ConfirmArgs = parse_args(arguments)?;
            json_result(settings::erase_all_data_exec(app, args.confirm).await)
        }
        "get_settings" => json_result(settings::get_settings_exec(app)),
        "list_workspace_dir" => {
            json_result(workspace_tree::list_workspace_dir_exec(app, parse_args(arguments)?))
        }
        "workspace_git_status" => json_result(
            workspace_tree::workspace_git_status_exec(app, parse_args(arguments)?).await,
        ),
        "read_workspace_file" => json_result(
            workspace_tree::read_workspace_file_exec(app, parse_args(arguments)?).await,
        ),
        "write_workspace_file" => {
            json_result(workspace_tree::write_workspace_file_exec(app, parse_args(arguments)?))
        }
        "set_setting" => {
            let args: settings::SetSettingArgs = parse_args(arguments)?;
            json_result(settings::set_setting_exec(app, args).await)
        }
        "get_usage_analytics" => json_result(usage_analytics::get_usage_analytics_exec(
            app,
            parse_args(arguments)?,
        )),

        "get_plan_usage" => {
            json_result(usage::get_plan_usage_exec(app, parse_args(arguments)?).await)
        }
        "refresh_plan_usage" => {
            json_result(usage::refresh_plan_usage_exec(app, parse_args(arguments)?).await)
        }

        "global_search" => json_result(search::global_search_exec(app, parse_args(arguments)?)),
        "command_search" => json_result(command_search::command_search_exec(
            app,
            parse_args(arguments)?,
        )),
        "history_search" => json_result(history::history_search_exec(
            app,
            bound_project_id,
            parse_args(arguments)?,
        )),
        "history_read" => json_result(history::history_read_exec(
            app,
            bound_project_id,
            parse_args(arguments)?,
        )),
        "list_turn_work_steps" => json_result(history::list_turn_work_steps_exec(
            app,
            bound_project_id,
            parse_args(arguments)?,
        )),
        "pty_spawn" => json_result(pty::pty_spawn_exec(app, parse_args(arguments)?)),
        "pty_list" => json_ok(pty::pty_list_exec(app, parse_args(arguments)?)),
        "pty_load_workspace" => json_ok(pty::pty_load_workspace_exec(app, parse_args(arguments)?)),
        "pty_restore_workspace" => json_result(pty::pty_restore_workspace_exec(app)),
        "pty_resume" => json_result(pty::pty_resume_exec(app, parse_args(arguments)?)),
        "pty_save_workspace_state" => {
            json_result(pty::pty_save_workspace_state_exec(app, parse_args(arguments)?))
        }
        "pty_set_session_title" => {
            json_result(pty::pty_set_session_title_exec(app, parse_args(arguments)?))
        }
        "pty_write" => json_result(pty::pty_write_exec(app, parse_args(arguments)?)),
        "pty_resize" => json_result(pty::pty_resize_exec(app, parse_args(arguments)?)),
        "pty_kill" => json_result(pty::pty_kill_exec(app, parse_args(arguments)?)),
        "web_search" => json_result(
            web_search::web_search_exec(app, bound_project_id, parse_args(arguments)?).await,
        ),
        "firecrawl" => json_result(
            firecrawl::firecrawl_exec(app, caller, bound_project_id, parse_args(arguments)?).await,
        ),
        "get_firecrawl_status" => json_result(firecrawl::get_firecrawl_status_exec(app)),
        "read_tweet" => json_result(tweet::read_tweet_exec(parse_args(arguments)?).await),
        "whisper_status" => json_result(transcription::whisper_status_exec(app)),
        "transcribe_audio" => {
            json_result(transcription::transcribe_audio_exec(app, parse_args(arguments)?).await)
        }
        "whisper_download" => {
            json_result(transcription::whisper_download_exec(app, parse_args(arguments)?).await)
        }
        "whisper_delete_model" => {
            json_result(transcription::whisper_delete_model_exec(app, parse_args(arguments)?))
        }

        "run_memory_review" => {
            json_result(learning::run_memory_review_exec(app, parse_args(arguments)?).await)
        }
        "list_learning_suggestions" => json_result(learning::list_learning_suggestions_exec(
            app,
            parse_args(arguments)?,
        )),
        "apply_learning_suggestion" => json_result(learning::apply_learning_suggestion_exec(
            app,
            parse_args(arguments)?,
        )),
        "dismiss_learning_suggestion" => json_result(learning::dismiss_learning_suggestion_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_project_memories" => json_result(learning::list_project_memories_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_project_memory" => json_result(learning::save_project_memory_exec(
            app,
            parse_args(arguments)?,
        )),
        "get_context_graph" => json_result(learning::get_context_graph_exec(
            app,
            parse_args(arguments)?,
        )),
        "memory_graph_query" => json_result(learning::memory_graph_query_exec(
            app,
            parse_args(arguments)?,
        )),
        "memory_graph_save" => json_result(learning::memory_graph_save_exec(
            app,
            parse_args(arguments)?,
        )),

        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}

#[cfg(test)]
#[path = "../../../tests/agent_settings_tests.rs"]
mod agent_settings_tests;

#[cfg(test)]
#[path = "../../../tests/dispatcher_security_tests.rs"]
mod dispatcher_security_tests;
