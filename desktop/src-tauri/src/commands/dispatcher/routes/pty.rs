use serde_json::Value;

use crate::commands::{pty};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_ok, json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "pty_spawn" => json_result(pty::pty_spawn_exec(app, parse_args(arguments)?)),
        "pty_list" => json_ok(pty::pty_list_exec(app, parse_args(arguments)?)),
        "pty_load_workspace" => json_ok(pty::pty_load_workspace_exec(app, parse_args(arguments)?)),
        "pty_restore_workspace" => json_result(pty::pty_restore_workspace_exec(app)),
        "pty_resume" => json_result(pty::pty_resume_exec(app, parse_args(arguments)?)),
        "pty_save_workspace_state" => {
            json_result(pty::pty_save_workspace_state_exec(app, parse_args(arguments)?))
        }
        "pty_set_session_title" => {
            json_result(pty::pty_set_session_title_exec(app, parse_args(arguments)?))
        }
        "pty_write" => json_result(pty::pty_write_exec(app, parse_args(arguments)?)),
        "pty_resize" => json_result(pty::pty_resize_exec(app, parse_args(arguments)?)),
        "pty_set_keep_awake" => json_result(pty::pty_set_keep_awake_exec(app, parse_args(arguments)?)),
        "pty_reorder_sessions" => {
            json_result(pty::pty_reorder_sessions_exec(app, parse_args(arguments)?))
        }
        "pty_kill" => json_result(pty::pty_kill_exec(app, parse_args(arguments)?)),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
