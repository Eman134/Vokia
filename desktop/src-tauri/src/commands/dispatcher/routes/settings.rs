use serde_json::Value;

use crate::commands::{settings};

use super::CommandCall;
use super::super::dispatch::{ConfirmArgs, DispatchError};
use super::super::response::{json_ok, json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "db_problem" => json_ok(settings::db_problem_exec(app)),
        "erase_all_data" => {
            let args: ConfirmArgs = parse_args(arguments)?;
            json_result(settings::erase_all_data_exec(app, args.confirm).await)
        }
        "get_settings" => json_result(settings::get_settings_exec(app)),
        "set_setting" => {
            let args: settings::SetSettingArgs = parse_args(arguments)?;
            json_result(settings::set_setting_exec(app, args).await)
        }
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
