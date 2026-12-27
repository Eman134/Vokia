use serde_json::Value;

use crate::commands::{attachments};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "save_attachment_files" => {
            json_result(attachments::save_attachment_files_exec(app, parse_args(arguments)?).await)
        }
        "discard_attachment" => {
            json_result(attachments::discard_attachment_exec(app, parse_args(arguments)?).await)
        }
        "read_attachment_preview" => json_result(attachments::read_attachment_preview_exec(
            app,
            parse_args(arguments)?,
        )),
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
