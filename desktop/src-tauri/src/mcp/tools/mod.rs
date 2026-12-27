mod artifacts;
mod backlog;
mod budget;
mod coordination;
mod definitions;
mod dispatch;
mod frequent;
mod memory_args;
mod names;
mod schema;
mod scope;
pub(super) mod shell;
mod shell_distill;
mod texts;

pub(crate) use backlog::card_text;
pub(in crate::mcp) use budget::narrow_for_scope;
#[cfg(test)]
pub(crate) use budget::{
    check_tools_list_budget, definitions_for_scope, tools_list_payload_bytes,
    TOOLS_LIST_COORDINATOR_MAX_BYTES, TOOLS_LIST_WORKER_MAX_BYTES,
};
pub(super) use definitions::decision_kind_names;
pub use definitions::definitions;
pub(crate) use definitions::is_tool;
pub use dispatch::call;
pub(in crate::mcp) use frequent::frequent_schemas;
use dispatch::result;
use names::*;
pub(super) use names::{APP_COMMAND_CALL, SHELL, WORKER_COMMAND_DOMAINS};
use schema::parse;
pub(crate) use scope::visible;
pub use scope::ToolScope;
pub(crate) use texts::MAX_DELEGATIONS_PER_REPLY;
use texts::*;

#[cfg(test)]
use memory_args::{McpMemoryQueryArgs, McpMemorySaveArgs};

#[cfg(test)]
#[path = "../../../tests/mcp_schema_tests.rs"]
mod schema_tests;
