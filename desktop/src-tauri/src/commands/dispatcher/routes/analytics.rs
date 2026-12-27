use serde_json::Value;

use crate::commands::{usage_analytics};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "get_usage_analytics" => json_result(usage_analytics::get_usage_analytics_exec(
            app,
            parse_args(arguments)?,
        )),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
