use serde_json::Value;

use crate::commands::{ephemeral, team};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_ok, json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "send_request" => json_result(team::send_request_exec(app, parse_args(arguments)?).await),
        "answer_permission" => {
            json_result(team::answer_permission_exec(app, parse_args(arguments)?))
        }
        "answer_decision" => {
            let args: team::AnswerDecisionArgs = parse_args(arguments)?;
            json_result(team::answer_decision_exec(app, args).await)
        }
        "dismiss_decision" => {
            json_result(team::dismiss_decision_exec(app, parse_args(arguments)?))
        }
        "list_agent_pauses" => json_result(team::list_agent_pauses_exec(app)),
        "list_interrupted_runs" => json_result(team::list_interrupted_runs_exec(app)),
        "resume_interrupted_run" => {
            json_result(team::resume_interrupted_run_exec(app, parse_args(arguments)?).await)
        }
        "discard_interrupted_run" => json_result(team::discard_interrupted_run_exec(
            app,
            parse_args(arguments)?,
        )),
        "set_agent_paused" => json_result(team::set_agent_paused_exec(app, parse_args(arguments)?)),
        "stop_agent_turn" => json_result(team::stop_agent_turn_exec(app, parse_args(arguments)?).await),
        "steer_ephemeral_turn" => {
            json_result(ephemeral::steer_ephemeral_turn_exec(app, parse_args(arguments)?))
        }
        "list_ephemeral_room_errors" => json_result(ephemeral::list_ephemeral_room_errors_exec(app)),
        "set_ephemeral_room_error" => {
            json_result(ephemeral::set_ephemeral_room_error_exec(app, parse_args(arguments)?))
        }
        "list_queued_requests" => json_result(team::list_queued_requests_exec(app)),
        "request_target" => json_result(team::request_target_exec(app, parse_args(arguments)?)),
        "enqueue_queued_request" => json_result(team::enqueue_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "ask_btw" => json_result(team::ask_btw_exec(app, parse_args(arguments)?).await),
        "update_queued_request" => json_result(team::update_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "move_queued_request" => json_result(team::move_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "remove_queued_request" => json_result(team::remove_queued_request_exec(
            app,
            parse_args(arguments)?,
        )),
        "check_connection" => json_ok(team::check_connection_exec().await),
        "agent_console" => json_ok(team::agent_console_exec(app, parse_args(arguments)?)),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
