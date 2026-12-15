use serde::Serialize;

use super::super::work_steps::TurnWorkStepsRecord;

#[derive(Clone, Debug, Default)]
pub struct HistorySearchQuery {
    pub project_id: i64,
    pub query: String,
    pub agent: Option<String>,
    pub channel_id: Option<i64>,
    pub card_id: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorySearchHit {
    pub message_id: i64,
    pub timestamp: i64,
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    pub excerpt: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorySearchResponse {
    pub project_id: i64,
    pub query: String,
    pub total: usize,
    pub truncated: bool,
    pub results: Vec<HistorySearchHit>,
}

#[derive(Clone, Debug, Default)]
pub struct HistoryReadQuery {
    pub project_id: i64,
    pub message_id: Option<i64>,
    pub before_message_id: Option<i64>,
    pub limit: Option<usize>,
    pub offset: usize,
    pub agent: Option<String>,
    pub channel_id: Option<i64>,
    pub card_id: Option<String>,
    pub include_work_steps: bool,
    pub work_steps_offset: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryReadMessage {
    pub message_id: i64,
    pub timestamp: i64,
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    pub text: String,
    pub total_chars: usize,
    pub truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryWorkStepEntry {
    pub id: i64,
    pub agent: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    pub block: String,
    pub step_count: usize,
    pub omitted_count: usize,
    pub created_at: i64,
}

impl From<TurnWorkStepsRecord> for HistoryWorkStepEntry {
    fn from(record: TurnWorkStepsRecord) -> Self {
        Self {
            id: record.id,
            agent: record.agent,
            card_id: record.card_id,
            provider: record.provider,
            block: record.block,
            step_count: record.step_count,
            omitted_count: record.omitted_count,
            created_at: record.created_at,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryReadResponse {
    pub project_id: i64,
    pub messages: Vec<HistoryReadMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_before_message_id: Option<i64>,
    pub has_more: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub work_steps: Vec<HistoryWorkStepEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_work_steps_offset: Option<usize>,
}

// O que o agente tentou ler de outro projeto: uma mensagem ou o cursor da página.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossProjectRef {
    Message(i64),
    Cursor(i64),
}
