use serde_json::Value;

use crate::commands::{backlog, card_workspace, issue_sync, sprints};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller, bound_project_id: _, name, arguments, .. } = call;
    match name {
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
            json_result(backlog::move_backlog_item_exec(app, caller, parse_args(arguments)?))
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
        "stop_task_run" => {
            json_result(backlog::stop_task_run_exec(app, parse_args(arguments)?).await)
        }
        "save_item_plan" => json_result(backlog::save_item_plan_exec(app, caller, parse_args(arguments)?)),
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
        "list_tracker_issues" => json_result(
            issue_sync::list_tracker_issues_exec(app, parse_args(arguments)?).await,
        ),
        "import_tracker_issues" => json_result(issue_sync::import_tracker_issues_exec(
            app,
            parse_args(arguments)?,
        )),
        "get_project_card_settings" => json_result(
            issue_sync::get_project_card_settings_exec(app, parse_args(arguments)?).await,
        ),
        "set_project_card_settings" => json_result(issue_sync::set_project_card_settings_exec(
            app,
            parse_args(arguments)?,
        )),
        "prepare_item_workspace" => json_result(
            issue_sync::prepare_item_workspace_exec(app, parse_args(arguments)?).await,
        ),
        "create_project_worktree" => json_result(
            crate::commands::project_worktree::create_project_worktree_exec(
                app,
                parse_args(arguments)?,
            )
            .await,
        ),
        "set_backlog_responsible" => json_result(backlog::set_backlog_responsible_exec(
            app,
            parse_args(arguments)?,
            caller,
        )),
        "archive_backlog_item" => json_result(backlog::archive_backlog_item_exec(
            app,
            parse_args(arguments)?,
        )),
        "duplicate_backlog_item" => json_result(backlog::duplicate_backlog_item_exec(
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
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
