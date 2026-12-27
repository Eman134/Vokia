use serde_json::Value;

use crate::commands::{inbox, unread};

use super::CommandCall;
use super::super::dispatch::DispatchError;
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "ack_inbox_item" => json_result(inbox::ack_inbox_item_exec(app, parse_args(arguments)?)),
        "list_inbox_acks" => json_result(inbox::list_inbox_acks_exec(app, parse_args(arguments)?)),
        "list_unread" => json_result(unread::list_unread_exec(app, parse_args(arguments)?)),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
