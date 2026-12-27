use serde_json::Value;

use super::names::{
    APP_COMMANDS_LIST, APP_COMMAND_CALL, LIST_BACKLOG, MEMORY_GRAPH_QUERY, POST_CHANNEL_MESSAGE, READ_CARD, SHELL,
    UPDATE_CARD,
};
use crate::i18n::{text, Locale};

// As mais chamadas com schema curto; as de schema grande (delegate, save_item_plan) não compensam ir em toda sessão.
const FREQUENT_TOOLS: [&str; 8] = [
    APP_COMMANDS_LIST,
    APP_COMMAND_CALL,
    MEMORY_GRAPH_QUERY,
    READ_CARD,
    LIST_BACKLOG,
    UPDATE_CARD,
    POST_CHANNEL_MESSAGE,
    SHELL,
];

pub(in crate::mcp) fn frequent_schemas(definitions: &[Value], locale: Locale) -> Option<String> {
    let lines: Vec<String> = definitions
        .iter()
        .filter_map(|definition| {
            let name = definition["name"].as_str().filter(|name| FREQUENT_TOOLS.contains(name))?;
            let description = definition["description"].as_str().unwrap_or_default();
            Some(format!("- {name}: {description} {}", definition["inputSchema"]))
        })
        .collect();
    (!lines.is_empty()).then(|| format!("{}\n{}", text(locale, "mcpFrequentTools.header"), lines.join("\n")))
}
