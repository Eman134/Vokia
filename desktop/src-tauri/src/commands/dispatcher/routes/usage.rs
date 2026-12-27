use serde_json::Value;

use crate::commands::{advisor, economy, routing, usage};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller, bound_project_id, name, arguments, .. } = call;
    match name {
        "ask_advisor" => json_result(
            advisor::ask_advisor_exec(app, caller, bound_project_id, parse_args(arguments)?).await,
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
        "get_plan_usage" => {
            json_result(usage::get_plan_usage_exec(app, parse_args(arguments)?).await)
        }
        "refresh_plan_usage" => {
            json_result(usage::refresh_plan_usage_exec(app, parse_args(arguments)?).await)
        }
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
