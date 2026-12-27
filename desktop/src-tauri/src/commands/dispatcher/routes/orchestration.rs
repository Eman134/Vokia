use serde_json::Value;

use crate::commands::{delivery, orchestration, turn_plan};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "get_orchestration" => json_result(orchestration::get_orchestration_exec(app)),
        "save_layer" => json_result(orchestration::save_layer_exec(app, parse_args(arguments)?)),
        "delete_layer" => json_result(orchestration::delete_layer_exec(
            app,
            parse_args(arguments)?,
        )),
        "reorder_layers" => json_result(orchestration::reorder_layers_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_team" => json_result(orchestration::save_team_exec(app, parse_args(arguments)?)),
        "delete_team" => json_result(orchestration::delete_team_exec(app, parse_args(arguments)?)),
        "place_agent" => json_result(orchestration::place_agent_exec(app, parse_args(arguments)?)),
        "unplace_agent" => json_result(orchestration::unplace_agent_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_team_flow" => json_result(orchestration::save_team_flow_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_final_validation" => json_result(orchestration::set_final_validation_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_judge_full_flow" => json_result(orchestration::set_judge_full_flow_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_orchestration_settings" => json_result(
            orchestration::save_orchestration_settings_exec(app, parse_args(arguments)?),
        ),
        "list_agent_activity" => json_result(orchestration::list_agent_activity_exec(app)),
        "queue_metrics" => json_result(orchestration::queue_metrics_exec(app)),
        "list_agent_copies" => json_result(orchestration::list_agent_copies_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_orch_events" => json_result(delivery::list_orch_events_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_turn_checkpoints" => json_result(delivery::list_turn_checkpoints_exec(
            app,
            parse_args(arguments)?,
        )),
        "create_turn_checkpoint" => json_result(delivery::create_turn_checkpoint_exec(
            app,
            parse_args(arguments)?,
        )),
        "restore_turn_checkpoint" | "restore_checkpoint" => {
            json_result(delivery::restore_turn_checkpoint_exec(
                app,
                parse_args(arguments)?,
            ))
        }
        "preview_turn_checkpoint" => json_result(delivery::preview_turn_checkpoint_exec(
            app,
            parse_args(arguments)?,
        )),
        "diff_turn_checkpoints" => json_result(delivery::diff_turn_checkpoints_exec(
            app,
            parse_args(arguments)?,
        )),
        "run_project_checks" => json_result(delivery::run_project_checks_exec(
            app,
            parse_args(arguments)?,
        )),
        "get_card_diff" => json_result(delivery::get_card_diff_exec(app, parse_args(arguments)?)),
        "return_card_with_comments" => json_result(delivery::return_card_with_comments_exec(
            app,
            parse_args(arguments)?,
        )),
        "accept_card_review" => json_result(delivery::accept_card_review_exec(
            app,
            parse_args(arguments)?,
        )),
        "open_card_pr" => json_result(delivery::open_card_pr_exec(app, parse_args(arguments)?)),
        "check_card_pr" => json_result(delivery::check_card_pr_exec(app, parse_args(arguments)?)),
        "get_card_git_status" => json_result(delivery::get_card_git_status_exec(
            app,
            parse_args(arguments)?,
        )),
        "get_turn_plan" => json_result(turn_plan::get_turn_plan_exec(app, parse_args(arguments)?)),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
