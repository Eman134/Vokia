use serde::Deserialize;

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct McpMemoryQueryArgs {
    pub(super) query: String,
    #[serde(default)]
    pub(super) limit: Option<usize>,
    #[serde(default)]
    pub(super) intent: crate::commands::learning::QueryIntent,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct McpMemorySaveArgs {
    pub(super) fact: String,
    #[serde(default)]
    pub(super) category: Option<String>,
    #[serde(default)]
    pub(super) files: Vec<String>,
    #[serde(default)]
    pub(super) card_id: Option<String>,
    #[serde(default)]
    pub(super) keywords: Vec<String>,
    #[serde(default)]
    pub(super) relations: Vec<crate::commands::learning::MemoryRelationInput>,
}
