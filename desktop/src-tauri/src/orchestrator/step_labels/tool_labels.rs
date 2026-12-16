use serde_json::Value;

use super::arg_extract::{first_str, parse_maybe_json_string};
use super::labels::{StepAction, label_for_action_with_home};
use super::sanitize::sanitize_arg;

const VOKIA_TOOL_PREFIX: &str = "mcp__vokia__";
const APP_COMMAND_TOOL: &str = "app_command_call";
const WEB_SEARCH_COMMAND: &str = "web_search";

// Cada provedor nomeia o mesmo argumento de um jeito; vale a primeira chave presente.
const READ_PATH_KEYS: &[&str] = &["file_path", "path", "Path", "target_file", "AbsolutePath", "filename", "file"];
const EDIT_PATH_KEYS: &[&str] = &["file_path", "path", "Path", "target_file", "TargetFile", "notebook_path", "filename", "file"];
const LIST_PATH_KEYS: &[&str] = &["path", "Path", "dir", "directory", "DirectoryPath", "SearchDirectory", "pattern"];
const SEARCH_QUERY_KEYS: &[&str] = &["pattern", "query", "Query", "regex", "text"];
const WEB_QUERY_KEYS: &[&str] = &["query", "q", "search_query", "term"];
const URL_KEYS: &[&str] = &["url", "Url", "uri"];
const COMMAND_KEYS: &[&str] = &["command", "CommandLine", "cmd", "script"];
const GRAPH_QUERY_KEYS: &[&str] = &["query", "q"];

enum ToolKind {
    Read,
    Edit,
    List,
    Search,
    WebSearch,
    WebFetch,
    Shell,
    GraphQuery,
    GraphSave,
}

impl ToolKind {
    fn of(name: &str) -> Option<Self> {
        Some(match name {
            "read" | "read_file" | "view_file" | "file_read" => Self::Read,
            "edit"
            | "multiedit"
            | "write"
            | "write_file"
            | "edit_file"
            | "replace_file_content"
            | "multi_replace_file_content"
            | "write_to_file"
            | "notebookedit"
            | "apply_patch"
            | "patch"
            | "str_replace_editor" => Self::Edit,
            "glob" | "listfiles" | "list_files" | "list_dir" | "ls" | "find_by_name" | "file_search" => Self::List,
            "grep" | "grep_search" | "search" | "search_files" | "ripgrep" | "code_search" | "find_in_files" => {
                Self::Search
            }
            "web_search" | "websearch" | "search_web" | "google_search" | "brave_search" => Self::WebSearch,
            "webfetch" | "web_fetch" | "fetch" | "fetch_url" | "url_fetch" | "read_url_content" | "http_get" => {
                Self::WebFetch
            }
            "bash" | "shell" | "run_command" | "exec" | "execute" | "terminal" | "command" | "powershell" | "pwsh"
            | "cmd" => Self::Shell,
            "memory_graph_query" => Self::GraphQuery,
            "memory_graph_save" => Self::GraphSave,
            _ => return None,
        })
    }
}

fn field<'a>(input: &'a Value, keys: &[&str]) -> Option<&'a str> {
    let values: Vec<Option<&Value>> = keys.iter().map(|key| input.get(*key)).collect();
    first_str(&values)
}

pub(super) fn label_for_tool_with_home(name: &str, input: &Value, home: Option<&str>) -> Option<String> {
    let lower = name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    let normalized_name = lower.strip_prefix(VOKIA_TOOL_PREFIX).unwrap_or(lower.as_str());
    if normalized_name == APP_COMMAND_TOOL && input.get("name").and_then(Value::as_str) == Some(WEB_SEARCH_COMMAND) {
        let args = parse_maybe_json_string(input.get("arguments"));
        let query = field(args.as_ref().unwrap_or(&Value::Null), WEB_QUERY_KEYS);
        return label_for_action_with_home(StepAction::WebSearch { query }, home);
    }
    let action = match ToolKind::of(normalized_name)? {
        ToolKind::Read => StepAction::Read { path: field(input, READ_PATH_KEYS).unwrap_or("") },
        ToolKind::Edit => StepAction::Edit { path: field(input, EDIT_PATH_KEYS).unwrap_or("") },
        ToolKind::List => StepAction::List { path: field(input, LIST_PATH_KEYS) },
        ToolKind::Search => StepAction::Search { query: field(input, SEARCH_QUERY_KEYS) },
        ToolKind::WebSearch => StepAction::WebSearch { query: field(input, WEB_QUERY_KEYS) },
        ToolKind::WebFetch => StepAction::WebFetch { url: field(input, URL_KEYS).unwrap_or("") },
        ToolKind::Shell => return shell_label(input, home),
        ToolKind::GraphQuery => return Some(graph_query_label(input)),
        ToolKind::GraphSave => {
            let category = field(input, &["category"]).unwrap_or("memória");
            return Some(format!("Salvando no grafo ({category})"));
        }
    };
    label_for_action_with_home(action, home)
}

// A tool `shell` do Vokia recebe um lote: o rótulo segue o primeiro comando e conta os demais.
fn shell_label(input: &Value, home: Option<&str>) -> Option<String> {
    let batch = input.get("commands").and_then(Value::as_array);
    let command = field(input, COMMAND_KEYS).or_else(|| first_str(&[batch.and_then(|commands| commands.first())]))?;
    let label = label_for_action_with_home(StepAction::Command { command }, home)?;
    match batch.map(Vec::len).filter(|count| *count > 1) {
        Some(count) => Some(format!("{label} (+{})", count - 1)),
        None => Some(label),
    }
}

fn graph_query_label(input: &Value) -> String {
    let cleaned = field(input, GRAPH_QUERY_KEYS).map(sanitize_arg).filter(|s| !s.is_empty());
    match cleaned {
        Some(term) => format!("Consultando grafo: '{term}'"),
        None => "Consultando grafo de memória".to_string(),
    }
}
