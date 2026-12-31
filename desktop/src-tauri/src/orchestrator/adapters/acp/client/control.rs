use serde_json::{json, Value as Json};

use crate::claude::ClaudeError;

use super::super::flavor::AcpSteeringMode;
use super::session::{AcpSessionHandle, ACP_RPC_TIMEOUT};

// Devolve false quando o provedor recebeu a mensagem e a devolveu sem ler.
pub(super) async fn steer_acp_session(handle: &AcpSessionHandle, message: &str) -> Result<bool, ClaudeError> {
    match handle.flavor.steering_mode() {
        AcpSteeringMode::CustomMethod(method) => {
            let params = json!({ "sessionId": handle.session_id, "message": message });
            let res = handle
                .transport
                .request(method, params, ACP_RPC_TIMEOUT)
                .await
                .map_err(ClaudeError::from)?;
            let unread = match res.get("unreadSteers") {
                Some(Json::Array(items)) => !items.is_empty(),
                other => other.and_then(Json::as_u64).is_some_and(|count| count > 0),
            };
            Ok(!unread)
        }
        AcpSteeringMode::SecondPrompt => {
            let params = json!({
                "sessionId": handle.session_id,
                "prompt": [{ "type": "text", "text": message }],
            });
            handle
                .transport
                .notify("session/prompt", params)
                .await
                .map_err(ClaudeError::from)?;
            Ok(true)
        }
    }
}

pub async fn interrupt_acp_session(handle: &AcpSessionHandle) -> Result<(), ClaudeError> {
    handle
        .transport
        .notify("session/cancel", json!({ "sessionId": handle.session_id }))
        .await
        .map_err(ClaudeError::from)
}
