use serde_json::{json, Value};

const JSONRPC_VERSION: &str = "2.0";
const REQUEST_ID: u64 = 1;

#[derive(Debug, PartialEq)]
pub(crate) enum Action {
    Help,
    ListTools { json_raw: bool },
    ListCommands { json_raw: bool, domain: Option<String> },
    CallTool { name: String, arguments: Value },
    CallCommand { name: String, arguments: Value },
}

impl Action {
    pub(crate) fn call_tool(name: &str, arguments: Value) -> Self {
        Action::CallTool { name: name.to_string(), arguments }
    }

    // Ajuda é local: não há requisição ao servidor.
    pub(crate) fn rpc_request(&self) -> Option<Value> {
        let (method, params) = match self {
            Action::Help => return None,
            Action::ListTools { .. } => ("tools/list", json!({})),
            Action::ListCommands { domain, .. } => (
                "commands/list",
                domain.as_ref().map_or_else(|| json!({}), |domain| json!({ "domain": domain })),
            ),
            Action::CallTool { name, arguments } => ("tools/call", json!({ "name": name, "arguments": arguments })),
            Action::CallCommand { name, arguments } => {
                ("commands/call", json!({ "name": name, "arguments": arguments }))
            }
        };
        Some(json!({ "jsonrpc": JSONRPC_VERSION, "id": REQUEST_ID, "method": method, "params": params }))
    }
}
