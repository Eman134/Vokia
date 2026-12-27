use serde_json::Value;

use crate::commands::{command_allowlist, execution_mode};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "get_execution_mode" => {
            json_result(execution_mode::get_execution_mode_exec(app, parse_args(arguments)?))
        }
        "get_command_allowlist" => json_result(command_allowlist::get_command_allowlist_exec(app)),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
