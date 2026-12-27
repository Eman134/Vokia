use serde_json::Value;

use crate::commands::{task_card};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "get_task_card" => json_result(task_card::get_task_card_exec(app, parse_args(arguments)?)),
        "list_task_cards" => json_result(task_card::list_task_cards_exec(app, parse_args(arguments)?)),
        "pause_task_run" => json_result(task_card::pause_task_run_exec(app, parse_args(arguments)?)),
        "resume_task_run" => json_result(task_card::resume_task_run_exec(app, parse_args(arguments)?)),
        "set_stage_review_gate" => {
            json_result(task_card::set_stage_review_gate_exec(app, parse_args(arguments)?))
        }
        "list_pending_decisions" => {
            json_result(task_card::list_pending_decisions_exec(app, parse_args(arguments)?))
        }
        "list_answered_decisions" => {
            json_result(task_card::list_answered_decisions_exec(app, parse_args(arguments)?))
        }
        "list_item_artifacts" => json_result(task_card::list_item_artifacts_exec(app, parse_args(arguments)?)),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
