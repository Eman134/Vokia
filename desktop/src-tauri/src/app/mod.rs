mod bootstrap;

use tauri::{Manager, RunEvent};

use crate::state::AppState;
use crate::{claude, commands, orchestrator, shell};

pub(crate) fn run() {
    let cli = tauri::async_runtime::block_on(claude::locate());
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(
            shell::handle_second_instance,
        ))
        .plugin(tauri_plugin_notification::init())
        .manage(AppState::new(cli))
        .invoke_handler(tauri::generate_handler![
            // team
            commands::team::cli_problem,
            commands::team::recheck_cli,
            commands::team::send_request,
            commands::team::answer_permission,
            commands::team::answer_decision,
            commands::team::dismiss_decision,
            commands::team::list_agent_pauses,
            commands::team::list_interrupted_runs,
            commands::team::resume_interrupted_run,
            commands::team::discard_interrupted_run,
            commands::team::set_agent_paused,
            commands::team::stop_agent_turn,
            commands::team::list_queued_requests,
            commands::team::request_target,
            commands::team::enqueue_queued_request,
            commands::team::update_queued_request,
            commands::team::move_queued_request,
            commands::team::remove_queued_request,
            commands::team::ask_btw,
            commands::team::check_connection,
            commands::team::agent_console,
            // projects
            commands::projects::list_projects,
            commands::projects::select_project,
            commands::projects::pick_folder,
            commands::projects::inspect_folder,
            commands::projects::inspect_github_repo,
            commands::projects::create_project,
            commands::projects::update_project,
            commands::projects::delete_project,
            commands::projects::pin_project,
            commands::projects::clear_conversation,
            commands::projects::load_history,
            commands::projects::load_history_page,
            commands::projects::load_thread_summaries,
            commands::projects::set_permission_level,
            commands::projects::list_permission_rules,
            commands::projects::delete_permission_rule,
            commands::execution_mode::set_execution_mode,
            commands::execution_mode::get_execution_mode,
            commands::economy::get_economy_level,
            commands::economy::set_economy_level,
            commands::economy::get_economy_config,
            commands::economy::set_economy_config,
            commands::advisor::get_advisor_config,
            commands::advisor::set_advisor_config,
            commands::mcp_connections::list_mcp_catalog,
            commands::mcp_connections::list_mcp_connections,
            commands::mcp_connections::save_mcp_connection,
            commands::mcp_connections::remove_mcp_connection,
            commands::mcp_connections::set_mcp_project_enabled,
            commands::mcp_connections::test_mcp_connection,
            commands::mcp_connections::import_mcp_json,
            commands::routing::get_routing_table,
            commands::routing::set_routing_table,
            commands::routing::set_step_model,
            // channels
            commands::channels::list_channels,
            commands::channels::create_channel,
            commands::channels::update_channel,
            commands::channels::delete_channel,
            // backlog
            commands::backlog::list_backlog,
            commands::backlog::save_backlog_item,
            commands::backlog::create_backlog_item,
            commands::backlog::create_request_from_proposal,
            commands::backlog::move_backlog_item,
            commands::backlog::reorder_backlog_column,
            commands::backlog::set_item_priority,
            commands::backlog::set_item_effort,
            commands::backlog::set_item_execution_style,
            commands::backlog::return_task,
            commands::backlog::stop_task_run,
            commands::task_card::get_task_card,
            commands::task_card::list_task_cards,
            commands::task_card::pause_task_run,
            commands::task_card::resume_task_run,
            commands::task_card::set_stage_review_gate,
            commands::task_card::list_pending_decisions,
            commands::task_card::list_item_artifacts,
            commands::backlog::save_item_plan,
            commands::backlog::add_backlog_label,
            commands::backlog::remove_backlog_label,
            commands::backlog::link_git_ref,
            commands::backlog::unlink_git_ref,
            commands::backlog::list_git_refs,
            commands::backlog::set_backlog_responsible,
            commands::backlog::archive_backlog_item,
            commands::backlog::restore_backlog_item,
            commands::backlog::list_archived_backlog_items,
            commands::backlog::delete_backlog_item,
            // sprints
            commands::sprints::list_sprints,
            commands::sprints::create_sprint,
            commands::sprints::update_sprint,
            commands::sprints::close_sprint,
            commands::sprints::delete_sprint,
            commands::sprints::set_item_sprint,
            // artifacts
            commands::artifacts::list_artifact_kinds,
            commands::artifacts::list_artifacts,
            commands::artifacts::get_artifact,
            commands::artifacts::create_artifact,
            commands::artifacts::update_artifact,
            commands::artifacts::delete_artifact,
            commands::artifacts::set_artifact_check,
            commands::artifacts::update_item_plan,
            commands::artifacts::import_plan,
            commands::artifacts::save_plan_markdown,
            commands::artifacts::pick_plan_file,
            commands::artifacts::pick_artifact_file,
            commands::artifacts::open_artifact_file,
            commands::artifacts::reveal_artifact_file,
            commands::artifacts::set_artifact_criterion,
            // attachments
            commands::attachments::pick_attachment_files,
            commands::attachments::save_attachment_files,
            commands::attachments::save_attachment_bytes,
            commands::attachments::discard_attachment,
            commands::attachments::read_attachment_preview,
            // agents
            commands::agents::list_agents,
            commands::agents::available_providers,
            commands::agents::create_agent,
            commands::agents::update_agent,
            commands::agents::delete_agent,
            commands::agents::set_agent_instructions,
            commands::agents::list_temporary_overrides,
            commands::agents::set_temporary_override,
            commands::agents::clear_temporary_override,
            commands::agents::clear_all_temporary_overrides,
            commands::agents::validate_agent_models,
            crate::decision::evaluate_prompt_quality,
            crate::decision::evaluate_plan_quality,
            crate::decision::record_decision_outcome,
            crate::decision::save_decision_model,
            crate::decision::export_decision_model,
            crate::decision::import_decision_model,
            crate::decision::calibrate_decision_from_graph,
            crate::decision::route_message_decision,
            crate::decision::record_routing_decision,
            commands::agents::update_builtin_llm,
            // roles
            commands::roles::role_list,
            commands::roles::role_create,
            commands::roles::role_update,
            commands::roles::role_delete,
            // orchestration
            commands::orchestration::get_orchestration,
            commands::orchestration::save_layer,
            commands::orchestration::delete_layer,
            commands::orchestration::reorder_layers,
            commands::orchestration::save_team,
            commands::orchestration::delete_team,
            commands::orchestration::place_agent,
            commands::orchestration::unplace_agent,
            commands::orchestration::save_team_flow,
            commands::orchestration::set_final_validation,
            commands::orchestration::set_judge_full_flow,
            commands::orchestration::save_orchestration_settings,
            commands::orchestration::list_agent_activity,
            commands::orchestration::queue_metrics,
            commands::orchestration::list_agent_copies,
            commands::delivery::list_orch_events,
            commands::delivery::list_turn_checkpoints,
            commands::delivery::create_turn_checkpoint,
            commands::delivery::restore_turn_checkpoint,
            commands::turn_plan::get_turn_plan,
            // providers
            commands::providers::list_providers,
            commands::providers::check_provider_status,
            commands::providers::get_active_llm,
            commands::providers::set_active_llm,
            commands::providers::set_provider_enabled,
            commands::providers::save_provider,
            commands::providers::delete_provider,
            commands::providers::discover_provider_models,
            commands::providers::inspect_cli,
            commands::providers::build_setup_prompt,
            commands::providers::test_provider_config,
            commands::providers::auto_configure_provider,
            commands::providers::start_provider_login,
            commands::providers::get_provider_login_state,
            commands::providers::submit_provider_login_code,
            commands::providers::cancel_provider_login,
            commands::providers::logout_provider,
            commands::providers::list_provider_env,
            commands::providers::set_provider_env,
            commands::providers::delete_provider_env,
            // settings
            commands::settings::db_problem,
            commands::settings::erase_all_data,
            commands::settings::get_settings,
            commands::settings::set_setting,
            // usage
            commands::usage::get_plan_usage,
            commands::usage::refresh_plan_usage,
            // analytics
            commands::usage_analytics::get_usage_analytics,
            // search
            commands::search::global_search,
            commands::command_search::command_search,
            commands::history::history_search,
            commands::history::history_read,
            commands::history::list_turn_work_steps,
            commands::web_search::web_search,
            commands::firecrawl::get_firecrawl_status,
            commands::firecrawl::save_firecrawl_settings,
            // learning
            commands::learning::run_memory_review,
            commands::learning::list_learning_suggestions,
            commands::learning::apply_learning_suggestion,
            commands::learning::dismiss_learning_suggestion,
            commands::learning::list_project_memories,
            commands::learning::save_project_memory,
            commands::learning::forget_project_memory,
            commands::learning::get_context_graph,
            commands::learning::memory_graph_query,
            commands::learning::memory_graph_save,
            commands::learning::scan_project_graph,
            // pty
            commands::pty::pty_spawn,
            commands::pty::pty_list,
            commands::pty::pty_load_workspace,
            commands::pty::pty_restore_workspace,
            commands::pty::pty_resume,
            commands::pty::pty_save_workspace_state,
            commands::pty::pty_set_session_title,
            commands::pty::pty_write,
            commands::pty::pty_resize,
            commands::pty::pty_kill,
            // window
            commands::window::hide_main_window,
            commands::window::quit_app
        ])
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            bootstrap::setup(app)?;
            orchestrator::spawn_delegation_watchdog(app.handle().clone());
            orchestrator::spawn_memory_review_idle_watcher(app.handle().clone());
            Ok(())
        })
        .on_window_event(shell::handle_main_window_event)
        .build(tauri::generate_context!())
        .expect("falha ao iniciar o app Vokia")
        .run(|app, event| {
            if matches!(event, RunEvent::Exit) {
                let state = app.state::<AppState>();
                let _ = orchestrator::graceful_shutdown(app, &state);
            }
        });
}
