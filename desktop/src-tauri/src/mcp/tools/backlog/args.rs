use serde::Deserialize;

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct ListArgs {
    pub(in crate::mcp::tools) column: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct LabelArgs {
    pub(in crate::mcp::tools) item_id: String,
    pub(in crate::mcp::tools) label: String,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct ResponsibleArgs {
    pub(in crate::mcp::tools) item_id: String,
    pub(in crate::mcp::tools) agent: String,
    #[serde(default)]
    pub(in crate::mcp::tools) public_id: Option<String>,
    #[serde(default, alias = "executionStyle")]
    pub(in crate::mcp::tools) execution_style: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct ItemArgs {
    pub(in crate::mcp::tools) item_id: String,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct ReadArgs {
    pub(in crate::mcp::tools) id: String,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct CreateArgs {
    pub(in crate::mcp::tools) title: String,
    pub(in crate::mcp::tools) description: Option<String>,
    pub(in crate::mcp::tools) priority: Option<String>,
    // Sessões retomadas ainda chamam com o nome antigo.
    #[serde(alias = "team")]
    pub(in crate::mcp::tools) flow: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct UpdateArgs {
    pub(in crate::mcp::tools) id: String,
    pub(in crate::mcp::tools) title: Option<String>,
    pub(in crate::mcp::tools) description: Option<String>,
    pub(in crate::mcp::tools) effort: Option<i64>,
    #[serde(default, alias = "executionStyle")]
    pub(in crate::mcp::tools) execution_style: Option<String>,
    #[serde(default)]
    pub(in crate::mcp::tools) completed_stage_ids: Vec<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct MoveArgs {
    pub(in crate::mcp::tools) id: String,
    pub(in crate::mcp::tools) column: String,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
#[serde(deny_unknown_fields)]
pub(in crate::mcp::tools) struct SubmitForReviewArgs {
    pub(in crate::mcp::tools) item_id: Option<String>,
    pub(in crate::mcp::tools) note: Option<String>,
}
