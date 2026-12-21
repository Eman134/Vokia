use super::super::console::ConsoleKind;
use super::super::console::ConsoleLine;
use super::model::ToolCategory;
use crate::commands::dispatcher::command_domain;
use crate::commands::dispatcher::APP_PREFIX;
use crate::mcp::tools::is_tool;
use serde_json::Value;
use std::borrow::Cow;

pub(super) const MCP_PREFIX: &str = "mcp__";

pub(super) const MCP_PROXY_ARGUMENT_FIELDS: [&str; 4] = ["Arguments", "arguments", "args", "input"];

pub(super) const MCP_PROXY_TOOL_FIELDS: [&str; 5] =
    ["ToolName", "tool_name", "toolName", "tool", "name"];

pub(super) const MCP_PROXY_SERVER_FIELDS: [&str; 4] =
    ["ServerName", "server_name", "serverName", "server"];

// CLIs que chamam MCP por uma ferramenta genérica (o Antigravity usa call_mcp_tool) trazem servidor, ferramenta e argumentos na entrada.
pub(super) const MCP_PROXY_TOOLS: [&str; 1] = ["call_mcp_tool"];

pub(super) const ELLIPSIS: char = '…';

pub(super) const ARGS_MAX_CHARS: usize = 240;

pub(super) const ARG_VALUE_MAX_CHARS: usize = 60;

pub(super) const NAME_MAX_CHARS: usize = 120;

pub(super) const NESTED_SUBJECT_FIELDS: [&str; 3] = ["draft", "edit", "role"];

pub(super) const SUBJECT_FIELDS: [&str; 8] = [
    "name", "title", "label", "agent", "channel", "itemId", "id", "key",
];

pub(super) const COMMAND_ARGUMENTS_FIELD: &str = "arguments";

pub(super) const COMMAND_NAME_FIELD: &str = "name";

pub(super) const APP_COMMAND_CALL_TOOL: &str = "app_command_call";

pub(super) const VOKIA_TOOL_PREFIX: &str = "mcp__vokia__";

pub(super) const TEXT_MAX_CHARS: usize = 300;

pub(super) fn name_of(text: &str) -> String {
    clean(text).chars().take(NAME_MAX_CHARS).collect()
}

// Comando do app chamado pelo agente: via a meta-tool `app_command_call` ou direto pelo nome do comando.
// Tool própria do MCP vem primeiro, porque pode ter o mesmo nome de um comando (ex.: list_agents).
pub(super) fn app_command<'a>(name: &str, input: &'a Value) -> Option<(String, &'a Value)> {
    let bare = name.strip_prefix(VOKIA_TOOL_PREFIX)?;
    if bare == APP_COMMAND_CALL_TOOL {
        let command = input[COMMAND_NAME_FIELD].as_str()?;
        let canonical = command.strip_prefix(APP_PREFIX).unwrap_or(command);
        return Some((canonical.to_string(), &input[COMMAND_ARGUMENTS_FIELD]));
    }
    let canonical = bare.strip_prefix(APP_PREFIX).unwrap_or(bare);
    (command_domain(canonical).is_some() && !is_tool(bare)).then(|| (canonical.to_string(), input))
}

// Desembrulha a chamada por proxy no nome `mcp__<servidor>__<ferramenta>` e nos argumentos reais.
pub(crate) fn unwrap_mcp_proxy(name: &str, input: &Value) -> Option<(String, Value)> {
    if !MCP_PROXY_TOOLS
        .iter()
        .any(|proxy| name.eq_ignore_ascii_case(proxy))
    {
        return None;
    }
    let field = |fields: &[&str]| {
        fields.iter().find_map(|field| {
            input[*field]
                .as_str()
                .map(str::trim)
                .filter(|text| !text.is_empty())
        })
    };
    let server = field(&MCP_PROXY_SERVER_FIELDS)?;
    let tool = field(&MCP_PROXY_TOOL_FIELDS)?;
    let arguments = MCP_PROXY_ARGUMENT_FIELDS
        .iter()
        .map(|field| &input[*field])
        .find(|value| !value.is_null())
        .map(|value| match value {
            Value::String(text) => serde_json::from_str(text).unwrap_or_else(|_| value.clone()),
            other => other.clone(),
        })
        .unwrap_or(Value::Null);
    Some((format!("{MCP_PREFIX}{server}__{tool}"), arguments))
}

// `chave=valor` por argumento, valores longos cortados: cabe numa linha de etapa sem despejar o payload.
// Aceita objeto ou JSON em texto (Codex manda `arguments` serializado).
pub(crate) fn tool_args_summary(input: &Value) -> Option<String> {
    let parsed;
    let input = match input {
        Value::String(text) => {
            parsed = serde_json::from_str::<Value>(text).ok()?;
            &parsed
        }
        other => other,
    };
    let Value::Object(fields) = input else {
        return None;
    };
    let pairs: Vec<String> = fields
        .iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| {
            let text = match value {
                Value::String(text) => text.split_whitespace().collect::<Vec<_>>().join(" "),
                other => other.to_string(),
            };
            format!("{key}={}", shortened(&text, ARG_VALUE_MAX_CHARS))
        })
        .collect();
    (!pairs.is_empty()).then(|| shortened(&pairs.join(" "), ARGS_MAX_CHARS))
}

pub(super) fn shortened(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    cut.push(ELLIPSIS);
    cut
}

pub(super) fn subject_of(arguments: &Value) -> Option<String> {
    subject_in(arguments).or_else(|| {
        NESTED_SUBJECT_FIELDS
            .iter()
            .find_map(|field| subject_in(&arguments[*field]))
    })
}

pub(super) fn subject_in(object: &Value) -> Option<String> {
    SUBJECT_FIELDS.iter().find_map(|field| {
        let text = match &object[*field] {
            Value::String(text) => text.trim().to_string(),
            Value::Number(number) => number.to_string(),
            _ => return None,
        };
        Some(name_of(&text)).filter(|subject| !subject.is_empty())
    })
}

pub(super) fn category_of(name: &str, input: &Value) -> ToolCategory {
    if let Some((command, _)) = app_command(name, input) {
        if command == "web_search" {
            return ToolCategory::Web;
        }
        return ToolCategory::App;
    }
    let lower = name.to_ascii_lowercase();
    if lower.starts_with(MCP_PREFIX) {
        return ToolCategory::Mcp;
    }
    match lower.as_str() {
        "read" => ToolCategory::Read,
        "edit" | "multiedit" | "write" | "notebookedit" => ToolCategory::Edit,
        "bash" => ToolCategory::Command,
        "grep" | "glob" => ToolCategory::Search,
        "ls" => ToolCategory::List,
        "webfetch" | "websearch" => ToolCategory::Web,
        "task" | "agent" => ToolCategory::Agent,
        "todowrite" | "taskcreate" | "taskupdate" => ToolCategory::Plan,
        _ => ToolCategory::Other,
    }
}

pub(super) fn shell_target(input: &Value) -> Option<String> {
    if let Some(commands) = input.get("commands").and_then(Value::as_array) {
        let non_empty: Vec<String> = commands
            .iter()
            .filter_map(Value::as_str)
            .map(|cmd| cmd.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|cmd| !cmd.is_empty())
            .collect();
        if let Some(first) = non_empty.first() {
            return Some(if non_empty.len() > 1 {
                format!("{first} (+{})", non_empty.len() - 1)
            } else {
                first.clone()
            });
        }
    }
    input
        .get("command")
        .and_then(Value::as_str)
        .map(|cmd| cmd.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|cmd| !cmd.is_empty())
}

pub(super) fn target_of<'a>(name: &str, input: &'a Value) -> Cow<'a, str> {
    if let Some((command, args)) = app_command(name, input) {
        if command == "web_search" {
            if let Some(query) = args.get("query").and_then(Value::as_str) {
                return Cow::Owned(query.to_string());
            }
        }
        return Cow::Owned(command);
    }
    if name
        .strip_prefix(VOKIA_TOOL_PREFIX)
        .is_some_and(|bare| bare.eq_ignore_ascii_case("shell"))
    {
        return Cow::Owned(shell_target(input).unwrap_or_default());
    }
    let field = match name.to_ascii_lowercase().as_str() {
        "read" | "edit" | "multiedit" | "write" => "file_path",
        "notebookedit" => "notebook_path",
        "bash" => "command",
        "grep" | "glob" => "pattern",
        "ls" => "path",
        "webfetch" => "url",
        "websearch" => "query",
        "task" | "agent" => "description",
        "taskcreate" => "subject",
        _ => return Cow::Borrowed(""),
    };
    Cow::Borrowed(input[field].as_str().unwrap_or_default())
}

// No Bash o agente diz em uma frase o que o comando faz; é o que se lê antes do comando cru.
pub(super) fn description_of(category: ToolCategory, input: &Value) -> Option<String> {
    if category != ToolCategory::Command {
        return None;
    }
    let text = input["description"].as_str()?.trim();
    (!text.is_empty()).then(|| clean(text))
}

pub(super) fn cut(text: &str) -> String {
    text.chars().take(TEXT_MAX_CHARS).collect()
}

pub(super) fn clean(text: &str) -> String {
    cut(&ConsoleLine::new(ConsoleKind::Text, text).text)
}
