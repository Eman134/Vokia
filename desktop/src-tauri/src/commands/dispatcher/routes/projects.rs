use serde_json::Value;

use crate::commands::{projects, work_hub};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_project_result, json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "list_projects" => json_result(projects::list_projects_exec(app)),
        "list_project_files" => {
            json_result(projects::list_project_files_exec(app, parse_args(arguments)?))
        }
        "list_global_active_threads" => json_result(work_hub::list_global_active_threads_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_pinned_threads" => json_result(work_hub::list_pinned_threads_exec(app)),
        "set_thread_pinned" => {
            json_result(work_hub::set_thread_pinned_exec(app, parse_args(arguments)?))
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
            json_project_result(projects::patch_project_exec(app, parse_args(arguments)?))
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
        "project_instructions_status" => json_result(projects::project_instructions_status_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_permission_rules" => json_result(projects::list_permission_rules_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_permission_results" => json_result(projects::list_permission_results_exec(
            app,
            parse_args(arguments)?,
        )),
        "delete_permission_rule" => json_result(projects::delete_permission_rule_exec(
            app,
            parse_args(arguments)?,
        )),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
