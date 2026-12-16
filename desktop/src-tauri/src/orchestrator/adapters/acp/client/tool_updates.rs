use std::collections::HashMap;

use serde_json::Value as Json;

use crate::claude::{
    tool_args_summary, unwrap_mcp_proxy, ToolActivity, ToolCategory, ToolStatus, TurnActivity,
};
use crate::orchestrator::adapters::ConsoleSink;
use crate::orchestrator::step_labels::label_for_tool;
use crate::orchestrator::work_steps::WorkStepCollector;

use super::super::terminal::TerminalOutputUpdate;

pub(super) fn record_terminal_link(update: &Json, tool_terminal_map: &mut HashMap<String, String>) {
    let Some(call_id) = update
        .get("toolCallId")
        .or_else(|| update.get("id"))
        .and_then(Json::as_str)
    else {
        return;
    };
    if let Some(items) = update.get("content").and_then(Json::as_array) {
        for item in items {
            if item.get("type").and_then(Json::as_str) == Some("terminal") {
                if let Some(term_id) = item.get("terminalId").and_then(Json::as_str) {
                    tool_terminal_map.insert(term_id.to_string(), call_id.to_string());
                }
            }
        }
    }
}

pub(super) fn apply_terminal_output_update(
    upd: TerminalOutputUpdate,
    tool_terminal_map: &HashMap<String, String>,
    activity: &mut TurnActivity,
    tool_index: &mut HashMap<String, usize>,
    console: Option<&ConsoleSink<'_>>,
) {
    let target_idx = tool_terminal_map
        .get(&upd.terminal_id)
        .and_then(|call_id| tool_index.get(call_id).copied())
        .or_else(|| {
            activity.tools.iter().rposition(|t| {
                t.category == ToolCategory::Command && t.status == ToolStatus::Running
            })
        });

    if let Some(idx) = target_idx {
        if let Some(tool) = activity.tools.get_mut(idx) {
            if !upd.tail_output.is_empty() {
                tool.result = Some(upd.tail_output);
            }
            if let Some(code) = upd.exit_code {
                tool.exit_code = Some(code);
            }
        }
    } else if !upd.tail_output.is_empty() {
        let idx = activity.tools.len();
        tool_index.insert(upd.terminal_id.clone(), idx);
        activity.tools.push(ToolActivity {
            call_id: upd.terminal_id,
            name: "Bash".to_string(),
            category: ToolCategory::Command,
            target: upd.command_label,
            status: if upd.exit_code.is_some() {
                if upd.exit_code == Some(0) {
                    ToolStatus::Ok
                } else {
                    ToolStatus::Failed
                }
            } else {
                ToolStatus::Running
            },
            description: None,
            added: None,
            removed: None,
            change: None,
            duration_ms: None,
            detail: None,
            result: Some(upd.tail_output),
            exit_code: upd.exit_code,
            args: None,
        });
    }

    if let Some(c) = console {
        c.live_activity(activity.clone());
    }
}

pub(super) fn tail_chars_str(text: &str, max_chars: usize) -> String {
    let total = text.chars().count();
    if total <= max_chars {
        return text.to_string();
    }
    let skip = total - max_chars;
    text.chars().skip(skip).collect()
}

const UNKNOWN_TOOL: &str = "tool";
const TOOL_OUTPUT_TAIL_CHARS: usize = 2000;

// Uma notificação `tool_call`/`tool_call_update` já interpretada, com o proxy MCP desembrulhado.
struct ToolCall {
    call_id: String,
    name: String,
    input: Json,
    category: ToolCategory,
    status: ToolStatus,
    args: Option<String>,
    target: String,
}

impl ToolCall {
    fn parse(update: &Json) -> Self {
        let call_id = update
            .get("toolCallId")
            .or_else(|| update.get("id"))
            .and_then(Json::as_str)
            .unwrap_or(UNKNOWN_TOOL)
            .to_string();
        let name = update
            .get("name")
            .or_else(|| update.get("toolName"))
            .or_else(|| update.get("title"))
            .and_then(Json::as_str)
            .unwrap_or(UNKNOWN_TOOL);
        let raw_input_val = update
            .get("rawInput")
            .or_else(|| update.get("args"))
            .or_else(|| update.get("input"))
            .or_else(|| update.get("arguments"));
        let parsed_input = raw_input_val
            .and_then(Json::as_str)
            .and_then(|s| serde_json::from_str::<Json>(s).ok());
        let raw_input = parsed_input
            .as_ref()
            .or(raw_input_val)
            .unwrap_or(&Json::Null);
        // O kind do proxy ("execute") diria comando; com o nome real, a categoria sai do prefixo mcp__.
        let proxied = unwrap_mcp_proxy(name, raw_input);
        let (name, input, kind) = match &proxied {
            Some((real_name, arguments)) => (real_name.as_str(), arguments, None),
            None => (name, raw_input, update.get("kind").and_then(Json::as_str)),
        };
        let category = infer_tool_category(kind, name);
        let args = matches!(category, ToolCategory::Mcp | ToolCategory::App)
            .then(|| tool_args_summary(input))
            .flatten();
        let location_path = update
            .pointer("/locations/0/path")
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        Self {
            call_id,
            name: name.to_string(),
            category,
            status: parse_acp_tool_status(update.get("status").and_then(Json::as_str)),
            args,
            target: extract_tool_target(input, location_path.unwrap_or(name)),
            input: input.clone(),
        }
    }

    fn merge_into(&self, existing: &mut ToolActivity, update: &Json) {
        existing.status = self.status;
        if existing.name == UNKNOWN_TOOL && self.name != UNKNOWN_TOOL {
            existing.name = self.name.clone();
            existing.category = self.category;
        }
        if (existing.target == existing.name || existing.target == UNKNOWN_TOOL)
            && self.target != self.name
        {
            existing.target = self.target.clone();
        }
        if existing.args.is_none() {
            existing.args = self.args.clone();
        }
        if let Some(out) = extract_tool_output(update) {
            existing.result = Some(self.merged_output(existing.result.as_deref(), out, update));
        }
    }

    // Saída parcial de um comando em andamento chega aos pedaços: acumula e guarda só o final.
    fn merged_output(&self, previous: Option<&str>, out: String, update: &Json) -> String {
        let is_raw = update.get("rawOutput").is_some() || update.get("output").is_some();
        if is_raw || self.status != ToolStatus::Running {
            return out;
        }
        let combined = match previous {
            Some(prev) if !out.starts_with(prev) => format!("{prev}\n{out}"),
            _ => out,
        };
        tail_chars_str(&combined, TOOL_OUTPUT_TAIL_CHARS)
    }

    fn to_activity(&self, update: &Json) -> ToolActivity {
        ToolActivity {
            call_id: self.call_id.clone(),
            name: self.name.clone(),
            category: self.category,
            target: self.target.clone(),
            status: self.status,
            description: None,
            added: None,
            removed: None,
            change: None,
            duration_ms: None,
            detail: None,
            result: extract_tool_output(update),
            exit_code: None,
            args: self.args.clone(),
        }
    }

    fn record_finished(&self, work_steps: &mut WorkStepCollector) {
        let status = match self.status {
            ToolStatus::Ok => "ok",
            ToolStatus::Failed => "failed",
            _ => return,
        };
        match self.category {
            ToolCategory::Command => work_steps.record_command(&self.target, None, status, None),
            _ => work_steps.record_tool(None, &self.name, self.args.as_deref(), status),
        }
    }

    fn step_label(&self, update: &Json) -> Option<String> {
        label_for_tool(&self.name, &self.input)
            .or_else(|| {
                update
                    .get("title")
                    .and_then(Json::as_str)
                    .map(str::to_string)
            })
            .or_else(|| Some(self.name.clone()))
    }
}

pub(super) fn apply_tool_call_update(
    update: &Json,
    activity: &mut TurnActivity,
    tool_index: &mut HashMap<String, usize>,
    work_steps: &mut WorkStepCollector,
) {
    let call = ToolCall::parse(update);
    match tool_index.get(&call.call_id).copied() {
        Some(idx) => {
            if let Some(existing) = activity.tools.get_mut(idx) {
                call.merge_into(existing, update);
            }
        }
        None => {
            tool_index.insert(call.call_id.clone(), activity.tools.len());
            activity.tools.push(call.to_activity(update));
        }
    }
    call.record_finished(work_steps);
    activity.current_step_label = call.step_label(update);
}

pub(super) fn extract_tool_output(update: &Json) -> Option<String> {
    if let Some(out) = update
        .get("rawOutput")
        .or_else(|| update.get("output"))
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| Some(v.to_string()))
        })
    {
        return Some(out);
    }
    update
        .get("content")
        .and_then(Json::as_array)
        .and_then(|arr| {
            let texts: Vec<&str> = arr
                .iter()
                .filter_map(|item| {
                    item.pointer("/content/text")
                        .or_else(|| item.get("text"))
                        .and_then(Json::as_str)
                })
                .collect();
            (!texts.is_empty()).then(|| texts.join("\n"))
        })
}

pub(super) fn extract_tool_target(input: &Json, fallback: &str) -> String {
    input
        .get("command")
        .or_else(|| input.get("CommandLine"))
        .or_else(|| input.get("file_path"))
        .or_else(|| input.get("path"))
        .or_else(|| input.get("Path"))
        .or_else(|| input.get("target_file"))
        .or_else(|| input.get("TargetFile"))
        .or_else(|| input.get("AbsolutePath"))
        .or_else(|| input.get("directory"))
        .or_else(|| input.get("DirectoryPath"))
        .or_else(|| input.get("query"))
        .or_else(|| input.get("Query"))
        .or_else(|| input.get("url"))
        .or_else(|| input.get("Url"))
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

pub(super) fn parse_acp_tool_status(raw: Option<&str>) -> ToolStatus {
    match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "completed" | "ok" | "done" | "success" => ToolStatus::Ok,
        "failed" | "error" | "cancelled" => ToolStatus::Failed,
        _ => ToolStatus::Running,
    }
}

pub(super) fn infer_tool_category(kind: Option<&str>, name: &str) -> ToolCategory {
    match kind.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "read" => ToolCategory::Read,
        "list" => ToolCategory::List,
        "edit" | "delete" | "move" => ToolCategory::Edit,
        "execute" | "command" | "bash" => ToolCategory::Command,
        "search" => ToolCategory::Search,
        "fetch" | "web" => ToolCategory::Web,
        _ => {
            let lower = name.to_ascii_lowercase();
            if lower.starts_with("mcp__vokia__") {
                ToolCategory::App
            } else if lower.starts_with("mcp__") {
                ToolCategory::Mcp
            } else if lower.contains("bash") || lower.contains("exec") || lower.contains("command")
            {
                ToolCategory::Command
            } else if lower.contains("edit") || lower.contains("write") {
                ToolCategory::Edit
            } else if lower.contains("read") {
                ToolCategory::Read
            } else if lower.contains("list_dir")
                || lower.contains("find_by_name")
                || lower == "glob"
            {
                ToolCategory::List
            } else if lower.contains("grep")
                || lower.contains("search_web")
                || lower.contains("web_search")
            {
                if lower.contains("web") {
                    ToolCategory::Web
                } else {
                    ToolCategory::Search
                }
            } else {
                ToolCategory::Other
            }
        }
    }
}
