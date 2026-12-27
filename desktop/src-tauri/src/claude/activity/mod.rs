mod diff;
mod model;
mod parser;
mod results;
mod subject;

pub use model::{ToolActivity, ToolCategory, ToolDetail, ToolStatus, TurnActivity};
pub(in crate::claude) use parser::ActivityParser;
pub(crate) use subject::{app_command, tool_args_summary, unwrap_mcp_proxy};

#[cfg(test)]
#[path = "../../../tests/activity_tests.rs"]
mod tests;
