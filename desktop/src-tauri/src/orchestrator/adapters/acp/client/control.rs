use serde_json::{json, Value as Json};

use crate::claude::ClaudeError;

use super::session::{ACP_RPC_TIMEOUT, AcpSessionHandle};
use super::super::flavor::{
    AcpSteeringMode,
};

pub async fn steer_acp_session(
    handle: &mut AcpSessionHandle,
    message: &str,
) -> Result<bool, ClaudeError> {
    match handle.flavor.steering_mode() {
        AcpSteeringMode::CustomMethod(method) => {
            let res = handle
                .transport
                .request(
                    method,
                    json!({
                        "sessionId": handle.session_id,
                        "message": message,
                    }),
                    ACP_RPC_TIMEOUT,
                )
                .await
                .map_err(ClaudeError::from)?;
            if let Some(unread) = res.get("unreadSteers").and_then(Json::as_array) {
                for item in unread {
                    if let Some(text) = item.as_str() {
                        handle.unread_steers.push(text.to_string());
                    }
                }
            } else if res
                .get("unreadSteers")
                .and_then(Json::as_u64)
                .is_some_and(|n| n > 0)
            {
                handle.unread_steers.push(message.to_string());
            }
            Ok(true)
        }
        AcpSteeringMode::SecondPrompt => {
            handle
                .transport
                .notify(
                    "session/prompt",
                    json!({
                        "sessionId": handle.session_id,
                        "prompt": [{ "type": "text", "text": message }],
                    }),
                )
                .await
                .map_err(ClaudeError::from)?;
            Ok(true)
        }
    }
}

pub async fn interrupt_acp_session(handle: &AcpSessionHandle) -> Result<(), ClaudeError> {
    handle
        .transport
        .notify(
            "session/cancel",
            json!({ "sessionId": handle.session_id }),
        )
        .await
        .map_err(ClaudeError::from)
}
