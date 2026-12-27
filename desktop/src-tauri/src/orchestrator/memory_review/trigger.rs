use serde::{Deserialize, Serialize};

use crate::db::ReviewMessageEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewTrigger {
    CardDone,
    TurnCadence,
    Idle,
    ClearConversation,
    Manual,
}

impl ReviewTrigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CardDone => "card-done",
            Self::TurnCadence => "turn-cadence",
            Self::Idle => "idle",
            Self::ClearConversation => "clear-conversation",
            Self::Manual => "manual",
        }
    }

    // Pedido explícito e conversa prestes a ser apagada não esperam: o primeiro é do usuário, a segunda não volta.
    pub(super) fn waits_after_failure(self) -> bool {
        matches!(self, Self::CardDone | Self::TurnCadence | Self::Idle)
    }

    pub fn parse(raw: Option<&str>) -> Self {
        match raw.unwrap_or("manual").trim().to_ascii_lowercase().as_str() {
            "card-done" | "done" => Self::CardDone,
            "turn-cadence" | "cadence" => Self::TurnCadence,
            "idle" => Self::Idle,
            "clear-conversation" | "clear" => Self::ClearConversation,
            _ => Self::Manual,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewOutcome {
    pub status: String,
    pub created_suggestions: usize,
    pub auto_applied: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

impl ReviewOutcome {
    pub(super) fn skipped(status: &str) -> Self {
        Self {
            status: status.to_string(),
            created_suggestions: 0,
            auto_applied: 0,
            provider_id: None,
            model: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PreCapturedSnapshot {
    pub messages: Vec<ReviewMessageEntry>,
    pub work_steps: Vec<String>,
    pub last_message_id: i64,
    pub last_step_id: i64,
}
