use serde_json::Value;

use crate::commands::{command_search, firecrawl, history, search, tweet, web_search, workspace_tree};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller, bound_project_id, origin, name, arguments } = call;
    match name {
        "search_workspace_files" => {
            json_result(workspace_tree::search_code_exec(app, parse_args(arguments)?).await)
        }
        "find_symbol" => json_result(workspace_tree::find_symbol_exec(app, parse_args(arguments)?).await),
        "global_search" => json_result(search::global_search_exec(app, parse_args(arguments)?)),
        "command_search" => json_result(command_search::command_search_exec(
            app,
            parse_args(arguments)?,
        )),
        "history_search" => json_result(history::history_search_exec(
            app,
            bound_project_id,
            parse_args(arguments)?,
        )),
        "history_read" => json_result(history::history_read_exec(
            app,
            bound_project_id,
            parse_args(arguments)?,
        )),
        "list_turn_work_steps" => json_result(history::list_turn_work_steps_exec(
            app,
            bound_project_id,
            parse_args(arguments)?,
        )),
        "web_search" => json_result(
            web_search::web_search_exec(app, parse_args(arguments)?).await,
        ),
        "firecrawl" => json_result(
            firecrawl::firecrawl_exec(
                app,
                caller,
                bound_project_id,
                origin.and_then(|origin| origin.room_id.as_deref()),
                parse_args(arguments)?,
            )
            .await,
        ),
        "get_firecrawl_status" => json_result(firecrawl::get_firecrawl_status_exec(app)),
        "read_tweet" => json_result(tweet::read_tweet_exec(parse_args(arguments)?).await),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
