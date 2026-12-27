use serde_json::Value;

use crate::commands::{call_recap, channels};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "list_channels" => json_result(channels::list_channels_exec(app, parse_args(arguments)?)),
        "create_channel" => json_result(channels::create_channel_exec(app, parse_args(arguments)?)),
        "update_channel" => json_result(channels::update_channel_exec(app, parse_args(arguments)?)),
        "delete_channel" => json_result(channels::delete_channel_exec(app, parse_args(arguments)?)),
        "post_call_recap" => {
            let mut args: call_recap::PostCallRecapArgs = parse_args(arguments)?;
            // Quem chama por MCP só publica em nome próprio.
            if let Some(agent) = caller {
                args.agent = agent.as_str().to_string();
            }
            json_result(call_recap::post_call_recap_exec(app, args))
        }
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
