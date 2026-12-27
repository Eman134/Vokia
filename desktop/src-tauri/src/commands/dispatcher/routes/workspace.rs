use serde_json::Value;

use crate::commands::{workspace_tree};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "list_workspace_dir" => {
            json_result(workspace_tree::list_workspace_dir_exec(app, parse_args(arguments)?))
        }
        "workspace_git_status" => json_result(
            workspace_tree::workspace_git_status_exec(app, parse_args(arguments)?).await,
        ),
        "git_checkout_branch" => json_result(
            workspace_tree::git_checkout_branch_exec(app, parse_args(arguments)?).await,
        ),
        "read_workspace_file" => json_result(
            workspace_tree::read_workspace_file_exec(app, parse_args(arguments)?).await,
        ),
        "write_workspace_file" => {
            json_result(workspace_tree::write_workspace_file_exec(app, parse_args(arguments)?))
        }
        "delete_workspace_file" => {
            json_result(workspace_tree::delete_workspace_file_exec(app, parse_args(arguments)?))
        }
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
