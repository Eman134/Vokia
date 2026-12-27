use serde_json::Value;

use crate::commands::{learning};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "run_memory_review" => {
            json_result(learning::run_memory_review_exec(app, parse_args(arguments)?).await)
        }
        "list_learning_suggestions" => json_result(learning::list_learning_suggestions_exec(
            app,
            parse_args(arguments)?,
        )),
        "apply_learning_suggestion" => json_result(learning::apply_learning_suggestion_exec(
            app,
            parse_args(arguments)?,
        )),
        "dismiss_learning_suggestion" => json_result(learning::dismiss_learning_suggestion_exec(
            app,
            parse_args(arguments)?,
        )),
        "list_project_memories" => json_result(learning::list_project_memories_exec(
            app,
            parse_args(arguments)?,
        )),
        "save_project_memory" => json_result(learning::save_project_memory_exec(
            app,
            parse_args(arguments)?,
        )),
        "get_context_graph" => json_result(learning::get_context_graph_exec(
            app,
            parse_args(arguments)?,
        )),
        "memory_graph_query" => json_result(learning::memory_graph_query_exec(
            app,
            parse_args(arguments)?,
        )),
        "memory_graph_save" => json_result(learning::memory_graph_save_exec(
            app,
            parse_args(arguments)?,
        )),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
