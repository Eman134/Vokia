use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct SetVariableArgs {
    pub(in crate::mcp::tools) name: String,
    pub(in crate::mcp::tools) op: String,
    pub(in crate::mcp::tools) value: Value,
    pub(in crate::mcp::tools) share: Option<bool>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct DelegateArgs {
    pub(in crate::mcp::tools) agent: String,
    // Sessões anteriores à v0.28 ainda chamam com `request` no histórico; o brief continua validado.
    #[serde(alias = "request")]
    pub(in crate::mcp::tools) task: String,
    pub(in crate::mcp::tools) what: Option<String>,
    pub(in crate::mcp::tools) why: Option<String>,
    #[serde(rename = "where")]
    pub(in crate::mcp::tools) where_: Option<String>,
    pub(in crate::mcp::tools) when: Option<String>,
    pub(in crate::mcp::tools) done: Option<String>,
    pub(in crate::mcp::tools) limits: Option<String>,
    pub(in crate::mcp::tools) returns: Option<String>,
    pub(in crate::mcp::tools) kind: Option<String>,
    pub(in crate::mcp::tools) event: Option<String>,
    pub(in crate::mcp::tools) item_id: Option<String>,
    pub(in crate::mcp::tools) ping_seconds: Option<u64>,
    pub(in crate::mcp::tools) notify: Option<bool>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct DecisionArgs {
    pub(in crate::mcp::tools) kind: String,
    pub(in crate::mcp::tools) title: String,
    pub(in crate::mcp::tools) detail: Option<String>,
    pub(in crate::mcp::tools) options: Option<Vec<String>>,
    #[serde(default)]
    pub(in crate::mcp::tools) questions: Vec<crate::events::DecisionQuestion>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct ProposalArgs {
    pub(in crate::mcp::tools) title: String,
    pub(in crate::mcp::tools) detail: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct CommandsListArgs {
    pub(in crate::mcp::tools) domain: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct ReportProblemArgs {
    pub(in crate::mcp::tools) problem: String,
    pub(in crate::mcp::tools) item_id: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(in crate::mcp::tools) struct PostChannelArgs {
    pub(in crate::mcp::tools) channel: String,
    pub(in crate::mcp::tools) text: String,
}
