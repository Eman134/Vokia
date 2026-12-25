mod delegation;
mod rooms;
mod title;
mod turn;

use serde::Serialize;

use crate::db::EphemeralMessage;

pub const EPHEMERAL_USER_MESSAGE_EVENT: &str = "ephemeral:user-message";
pub const EPHEMERAL_ASSISTANT_MESSAGE_EVENT: &str = "ephemeral:assistant-message";
pub const EPHEMERAL_TURN_AGENT_EVENT: &str = "ephemeral:turn-agent";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralUserMessageEvent {
    pub room_id: String,
    pub user_message: EphemeralMessage,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralAssistantMessageEvent {
    pub room_id: String,
    pub assistant_message: EphemeralMessage,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralTurnAgentEvent {
    pub room_id: String,
    pub agent_id: String,
    pub agent_name: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralTurnResult {
    pub user_message: EphemeralMessage,
    pub assistant_message: Option<EphemeralMessage>,
    pub error: Option<String>,
    pub room_title: Option<String>,
}

pub(crate) use delegation::emit_assistant_message;
pub use rooms::*;
pub use turn::*;
