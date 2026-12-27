use serde_json::Value;

use crate::commands::{transcription};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "whisper_status" => json_result(transcription::whisper_status_exec(app)),
        "transcribe_audio" => {
            json_result(transcription::transcribe_audio_exec(app, parse_args(arguments)?).await)
        }
        "whisper_download" => {
            json_result(transcription::whisper_download_exec(app, parse_args(arguments)?).await)
        }
        "whisper_delete_model" => {
            json_result(transcription::whisper_delete_model_exec(app, parse_args(arguments)?))
        }
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
