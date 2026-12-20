use serde::Deserialize;

use super::graph_model::{MemoryRelationKind, QueryIntent};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunMemoryReviewArgs {
    pub project_id: i64,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub card_id: Option<String>,
    #[serde(default)]
    pub trigger: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ListLearningSuggestionsArgs {
    #[serde(default)]
    pub project_id: Option<i64>,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyLearningSuggestionArgs {
    pub id: String,
    #[serde(default)]
    pub scope: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DismissLearningSuggestionArgs {
    pub id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListProjectMemoriesArgs {
    pub project_id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetContextGraphArgs {
    pub project_id: i64,
    #[serde(default)]
    pub compact: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MemoryRelationInput {
    pub to: String,
    pub predicate: MemoryRelationKind,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryGraphQueryArgs {
    pub project_id: i64,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub compact: bool,
    #[serde(default)]
    pub intent: QueryIntent,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryGraphSaveArgs {
    pub project_id: i64,
    pub fact: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub card_id: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub wing: Option<String>,
    #[serde(default)]
    pub room: Option<String>,
    #[serde(default)]
    pub supersede_id: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub relations: Vec<MemoryRelationInput>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgetProjectMemoryArgs {
    pub project_id: i64,
    pub memory_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProjectMemoryArgs {
    pub project_id: i64,
    pub fact: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
}
