use serde_json::Value;

use super::arg_extract::{extract_host, first_str, first_value, parse_maybe_json_string};
use super::programs::classify_program_tokens;
use super::sanitize::{current_home, file_basename, sanitize_arg, sanitize_list_path, truncate_arg};
use super::secrets::redact_secrets;
use super::shell_parse::{first_meaningful_segment, strip_command_prefixes, tokenize_shell, unwrap_shell_command};
use super::tool_labels::label_for_tool_with_home;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepAction<'a> {
    Read { path: &'a str },
    Edit { path: &'a str },
    List { path: Option<&'a str> },
    Search { query: Option<&'a str> },
    WebSearch { query: Option<&'a str> },
    WebFetch { url: &'a str },
    Command { command: &'a str },
}

pub fn label_for_action(action: StepAction<'_>) -> Option<String> {
    label_for_action_with_home(action, current_home().as_deref())
}

pub fn label_for_command(command: &str) -> Option<String> {
    label_for_command_with_home(command, current_home().as_deref())
}

pub fn label_for_tool(name: &str, input: &Value) -> Option<String> {
    label_for_tool_with_home(name, input, current_home().as_deref())
}

pub fn label_for_codex_item(item: &Value) -> Option<String> {
    label_for_codex_item_with_home(item, current_home().as_deref())
}

pub fn label_for_opencode_event(value: &Value) -> Option<String> {
    let part = &value["part"];
    let name = first_str(&[
        part.get("tool"),
        part.get("name"),
        value.get("tool"),
        value.get("name"),
    ])?;
    let input = first_value(&[
        part.pointer("/state/input"),
        part.get("input"),
        part.get("arguments"),
        value.get("input"),
        value.get("arguments"),
    ]);
    let owned = parse_maybe_json_string(input);
    label_for_tool(name, owned.as_ref().unwrap_or(&Value::Null))
}

pub fn label_for_antigravity_step(step: &Value) -> Option<String> {
    let name = first_str(&[
        step.get("tool_name"),
        step.get("name"),
        step.get("tool"),
        step.pointer("/tool_info/name"),
        step.pointer("/tool_call/name"),
        step.pointer("/tool_use/name"),
    ]);
    if let Some(tool_name) = name {
        let input = first_value(&[
            step.get("tool_input"),
            step.get("input"),
            step.get("arguments"),
            step.get("args"),
            step.pointer("/tool_info/parameters"),
            step.pointer("/tool_info/input"),
            step.pointer("/tool_call/input"),
            step.pointer("/tool_call/arguments"),
            step.pointer("/tool_use/input"),
        ]);
        let owned = parse_maybe_json_string(input);
        return label_for_tool(tool_name, owned.as_ref().unwrap_or(&Value::Null));
    }
    if let Some(cmd) = step.get("command").and_then(Value::as_str) {
        return label_for_command(cmd);
    }
    if let Some(query) = step.get("query").and_then(Value::as_str) {
        return label_for_action(StepAction::WebSearch { query: Some(query) });
    }
    None
}

pub(super) fn label_for_codex_item_with_home(item: &Value, home: Option<&str>) -> Option<String> {
    let item_type = item.get("type").and_then(Value::as_str).unwrap_or("");
    match item_type {
        "command_execution" | "commandExecution" => {
            if let Some(actions) = item
                .get("commandActions")
                .or_else(|| item.get("command_actions"))
                .and_then(Value::as_array)
            {
                for action in actions {
                    if let Some(label) = label_for_codex_command_action(action, home) {
                        return Some(label);
                    }
                }
            }
            let cmd = item
                .get("command")
                .or_else(|| item.get("aggregatedCommand"))
                .or_else(|| item.get("aggregated_command"))
                .and_then(Value::as_str)?;
            label_for_command_with_home(cmd, home)
        }
        "file_change" | "fileChange" | "patch_apply" | "patchApply" => {
            let path = item
                .get("changes")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|first| first.get("path").or_else(|| first.get("file_path")))
                .or_else(|| item.get("path"))
                .or_else(|| item.get("file_path"))
                .and_then(Value::as_str)
                .unwrap_or("");
            label_for_action_with_home(StepAction::Edit { path }, home)
        }
        "web_search" | "webSearch" => {
            let query = item
                .get("query")
                .or_else(|| item.pointer("/action/query"))
                .and_then(Value::as_str);
            label_for_action_with_home(StepAction::WebSearch { query }, home)
        }
        "mcp_tool_call" | "mcpToolCall" | "function_call" | "functionCall" | "tool_use"
        | "toolUse" => {
            let name = first_str(&[
                item.get("tool"),
                item.get("name"),
                item.pointer("/function/name"),
            ])?;
            let raw_input = first_value(&[
                item.get("arguments"),
                item.get("input"),
                item.pointer("/function/arguments"),
            ]);
            let owned = parse_maybe_json_string(raw_input);
            label_for_tool_with_home(name, owned.as_ref().unwrap_or(&Value::Null), home)
        }
        _ => None,
    }
}

pub(super) fn label_for_codex_command_action(action: &Value, home: Option<&str>) -> Option<String> {
    let kind = action
        .get("type")
        .or_else(|| action.get("kind"))
        .and_then(Value::as_str)?
        .to_ascii_lowercase();
    match kind.as_str() {
        "read" => {
            let path = first_str(&[action.get("path"), action.get("name")]).unwrap_or("");
            label_for_action_with_home(StepAction::Read { path }, home)
        }
        "edit" | "write" => {
            let path = first_str(&[action.get("path"), action.get("name")]).unwrap_or("");
            label_for_action_with_home(StepAction::Edit { path }, home)
        }
        "listfiles" | "list_files" | "list" => {
            let path = first_str(&[action.get("path"), action.get("dir")]);
            label_for_action_with_home(StepAction::List { path }, home)
        }
        "search" | "grep" => {
            let query = first_str(&[action.get("query"), action.get("pattern")]);
            label_for_action_with_home(StepAction::Search { query }, home)
        }
        "websearch" | "web_search" => {
            let query = first_str(&[action.get("query")]);
            label_for_action_with_home(StepAction::WebSearch { query }, home)
        }
        "unknown" | "command" => {
            let cmd = action.get("command").and_then(Value::as_str)?;
            label_for_action_with_home(StepAction::Command { command: cmd }, home)
        }
        _ => None,
    }
}

pub(super) fn label_for_action_with_home(action: StepAction<'_>, home: Option<&str>) -> Option<String> {
    match action {
        StepAction::Read { path } => Some(format_file_label("Lendo", "Lendo arquivo", path)),
        StepAction::Edit { path } => Some(format_file_label("Editando", "Editando arquivo", path)),
        StepAction::List { path } => {
            let cleaned = path.map(|p| sanitize_list_path(p, home)).filter(|s| !s.is_empty());
            Some(match cleaned {
                Some(dir) => format!("Listando {dir}"),
                None => "Listando arquivos".to_string(),
            })
        }
        StepAction::Search { query } => {
            let cleaned = query.map(sanitize_arg).filter(|s| !s.is_empty());
            Some(match cleaned {
                Some(term) => format!("Buscando '{term}'"),
                None => "Buscando texto nos arquivos".to_string(),
            })
        }
        StepAction::WebSearch { query } => {
            let cleaned = query.map(sanitize_arg).filter(|s| !s.is_empty());
            Some(match cleaned {
                Some(term) => format!("Pesquisando na web: '{term}'"),
                None => "Pesquisando na web…".to_string(),
            })
        }
        StepAction::WebFetch { url } => {
            let host = extract_host(&redact_secrets(url)).map(|h| truncate_arg(&h));
            Some(match host {
                Some(h) => format!("Acessando {h}"),
                None => "Acessando URL".to_string(),
            })
        }
        StepAction::Command { command } => label_for_command_with_home(command, home),
    }
}

pub(super) fn label_for_command_with_home(command: &str, home: Option<&str>) -> Option<String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return None;
    }
    let safe = redact_secrets(trimmed);
    let unwrapped = unwrap_shell_command(&safe, 0);
    let segment = first_meaningful_segment(&unwrapped)?;
    let tokens = tokenize_shell(segment);
    if tokens.is_empty() {
        return None;
    }
    let slice = strip_command_prefixes(&tokens);
    if slice.is_empty() {
        return None;
    }
    classify_program_tokens(slice, home)
}

pub(super) fn format_file_label(verb: &str, fallback: &str, path: &str) -> String {
    let safe = redact_secrets(path);
    let name = file_basename(&safe);
    if name.is_empty() {
        fallback.to_string()
    } else {
        format!("{verb} {}", truncate_arg(&name))
    }
}
