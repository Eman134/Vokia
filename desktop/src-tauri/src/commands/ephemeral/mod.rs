mod delegation;
mod errors;
mod room_turn;
mod rooms;
mod title;
mod turn;

use serde::Serialize;

use crate::db::{EphemeralMessage, InFlightEphemeralTurn};

pub const EPHEMERAL_USER_MESSAGE_EVENT: &str = "ephemeral:user-message";
pub const EPHEMERAL_ASSISTANT_MESSAGE_EVENT: &str = "ephemeral:assistant-message";
pub const EPHEMERAL_TURN_AGENT_EVENT: &str = "ephemeral:turn-agent";
pub const EPHEMERAL_ACTIVITY_EVENT: &str = "ephemeral:activity";
pub const EPHEMERAL_BRANCH_FINISHED_EVENT: &str = "ephemeral:branch-finished";
pub const EPHEMERAL_TURN_FINISHED_EVENT: &str = "ephemeral:turn-finished";
pub const EPHEMERAL_ROOM_RENAMED_EVENT: &str = "ephemeral:room-renamed";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralRoomRenamedEvent {
    pub room_id: String,
    pub title: String,
}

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
    // Um dos agentes que trabalham ao mesmo tempo na thread; não toma o lugar de quem delegou.
    pub branch: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralBranchFinishedEvent {
    pub room_id: String,
    pub agent_id: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralTurnFinishedEvent {
    pub room_id: String,
    // Ausente quando o envio falhou antes de o turno existir.
    pub turn_id: Option<String>,
    pub error: Option<String>,
    pub interrupted: Option<InFlightEphemeralTurn>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralTurnResult {
    pub turn_id: String,
    pub user_message: EphemeralMessage,
    pub assistant_message: Option<EphemeralMessage>,
    pub error: Option<String>,
    pub room_title: Option<String>,
}

pub(crate) use room_turn::{emit_assistant_message, post_agent_message};
pub(crate) use title::{apply_agent_title, extract_thread_title};
pub use errors::*;
pub use rooms::*;
pub use turn::*;

#[cfg(test)]
#[path = "../../../tests/ephemeral_turn_tests.rs"]
mod turn_tests;
