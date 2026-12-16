use std::time::Duration;

use serde_json::Value as Json;

use crate::claude::{
    tool_args_summary, ConsoleKind, ConsoleLine, ToolActivity, ToolCategory, ToolStatus,
};
use crate::orchestrator::step_labels::label_for_codex_item;

use super::collector::{CodexTurnCollector, TurnEventCallbacks};

pub(super) const COMMAND_OUTPUT_TAIL_CHARS: usize = 2000;
pub(super) const COMMAND_OUTPUT_EMIT_INTERVAL: Duration = Duration::from_millis(250);

pub(super) fn json_u64_any(obj: &Json, keys: &[&str]) -> Option<u64> {
    keys.iter()
        .find_map(|key| obj.get(*key).and_then(Json::as_u64))
}

pub(super) fn parse_tool_status(item: &Json, completed: bool) -> ToolStatus {
    match item
        .get("status")
        .and_then(Json::as_str)
        .unwrap_or(if completed {
            "completed"
        } else {
            "in_progress"
        })
        .to_ascii_lowercase()
        .as_str()
    {
        "failed" | "error" | "declined" => ToolStatus::Failed,
        "in_progress" | "inprogress" | "running" | "pending" => ToolStatus::Running,
        _ => ToolStatus::Ok,
    }
}

pub(super) fn extract_agent_message_text(item: &Json) -> Option<String> {
    if let Some(text) = item.get("text").and_then(Json::as_str) {
        return Some(text.to_string());
    }
    if let Some(content) = item.get("content").and_then(Json::as_array) {
        let joined: String = content
            .iter()
            .filter_map(|part| part.get("text").and_then(Json::as_str))
            .collect::<Vec<_>>()
            .join("");
        if !joined.is_empty() {
            return Some(joined);
        }
    }
    None
}

pub(super) fn extract_reasoning_text(item: &Json) -> Option<String> {
    if let Some(text) = item.get("text").and_then(Json::as_str) {
        return Some(text.to_string());
    }
    if let Some(summary) = item.get("summary").and_then(Json::as_array) {
        let joined = summary
            .iter()
            .filter_map(|entry| {
                entry
                    .as_str()
                    .or_else(|| entry.get("text").and_then(Json::as_str))
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.is_empty() {
            return Some(joined);
        }
    }
    None
}

pub(super) fn tail_chars(text: &str, max_chars: usize) -> String {
    let total = text.chars().count();
    if total <= max_chars {
        text.to_string()
    } else {
        text.chars().skip(total - max_chars).collect()
    }
}
impl CodexTurnCollector {
    pub(super) fn handle_item_event(
        &mut self,
        item: &Json,
        completed: bool,
        elapsed_ms: u64,
        callbacks: &mut TurnEventCallbacks<'_>,
    ) {
        let item_type = item.get("type").and_then(Json::as_str).unwrap_or("");
        let item_id = item
            .get("id")
            .and_then(Json::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("codex-item-{}", self.activity.tools.len() + 1));

        match item_type {
            "agentMessage" | "agent_message" => {
                if completed {
                    if let Some(text) = extract_agent_message_text(item) {
                        if !text.trim().is_empty() {
                            if !self.text_by_item.contains_key(&item_id) {
                                self.item_order.push(item_id.clone());
                            }
                            self.text_by_item.insert(item_id.clone(), text);
                            self.completed_items.insert(item_id, true);
                        }
                    }
                }
            }
            "reasoning" => {
                if let Some(text) = extract_reasoning_text(item) {
                    if !text.is_empty() {
                        match &mut self.activity.thinking_text {
                            Some(existing) if !existing.ends_with(&text) => {
                                if !existing.is_empty() {
                                    existing.push('\n');
                                }
                                existing.push_str(&text);
                            }
                            None => self.activity.thinking_text = Some(text),
                            _ => {}
                        }
                    }
                }
                self.activity.thinking_ms = Some(
                    self.activity
                        .thinking_ms
                        .unwrap_or(0)
                        .saturating_add(elapsed_ms),
                );
                self.activity.current_step_label = None;
                (callbacks.on_activity)(self.activity.clone());
            }
            "commandExecution" | "command_execution" => {
                let is_background = item
                    .get("isBackground")
                    .or_else(|| item.get("background"))
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
                if completed {
                    self.open_background_commands.remove(&item_id);
                } else if is_background {
                    self.open_background_commands.insert(item_id.clone(), true);
                }

                if let Some(label) = label_for_codex_item(item) {
                    self.activity.current_step_label = Some(label.clone());
                    if !completed {
                        (callbacks.on_console)(ConsoleLine::new(ConsoleKind::Tool, &label));
                    }
                }

                self.upsert_command_tool(&item_id, item, completed);
                (callbacks.on_activity)(self.activity.clone());
            }
            "fileChange" | "file_change" | "patchApply" | "patch_apply" => {
                if let Some(label) = label_for_codex_item(item) {
                    self.activity.current_step_label = Some(label.clone());
                    if !completed {
                        (callbacks.on_console)(ConsoleLine::new(ConsoleKind::Tool, &label));
                    }
                }
                if completed {
                    self.record_file_change_tools(&item_id, item);
                }
                (callbacks.on_activity)(self.activity.clone());
            }
            "mcpToolCall" | "mcp_tool_call" | "functionCall" | "function_call" | "toolUse"
            | "tool_use" => {
                if let Some(label) = label_for_codex_item(item) {
                    self.activity.current_step_label = Some(label.clone());
                    if !completed {
                        (callbacks.on_console)(ConsoleLine::new(ConsoleKind::Tool, &label));
                    }
                }
                self.upsert_mcp_tool(&item_id, item, completed);
                (callbacks.on_activity)(self.activity.clone());
            }
            "webSearch" | "web_search" => {
                if let Some(label) = label_for_codex_item(item) {
                    self.activity.current_step_label = Some(label.clone());
                    if !completed {
                        (callbacks.on_console)(ConsoleLine::new(ConsoleKind::Tool, &label));
                    }
                }
                self.upsert_web_search_tool(&item_id, item, completed);
                (callbacks.on_activity)(self.activity.clone());
            }
            _ => {}
        }
    }

    pub(super) fn upsert_command_tool(&mut self, item_id: &str, item: &Json, completed: bool) {
        let Some(command) = item
            .get("command")
            .or_else(|| item.get("aggregatedCommand"))
            .or_else(|| item.get("aggregated_command"))
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        let exit_code = item
            .get("exitCode")
            .or_else(|| item.get("exit_code"))
            .and_then(Json::as_i64)
            .and_then(|code| i32::try_from(code).ok());
        let duration_ms = item
            .get("durationMs")
            .or_else(|| item.get("duration_ms"))
            .and_then(Json::as_u64);
        let status = match exit_code {
            Some(0) => ToolStatus::Ok,
            Some(_) => ToolStatus::Failed,
            None => parse_tool_status(item, completed),
        };
        let output = item
            .get("aggregatedOutput")
            .or_else(|| item.get("aggregated_output"))
            .or_else(|| item.get("output"))
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| tail_chars(s, COMMAND_OUTPUT_TAIL_CHARS))
            .or_else(|| {
                self.command_outputs
                    .get(item_id)
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(|s| tail_chars(s, COMMAND_OUTPUT_TAIL_CHARS))
            });

        let description = label_for_codex_item(item);
        let entry = ToolActivity {
            call_id: item_id.to_string(),
            name: "Bash".to_string(),
            category: ToolCategory::Command,
            target: command.to_string(),
            status,
            description,
            added: None,
            removed: None,
            change: None,
            duration_ms,
            detail: None,
            result: output,
            exit_code,
            args: None,
        };
        self.upsert_tool(item_id, entry);
    }

    pub(super) fn record_file_change_tools(&mut self, item_id: &str, item: &Json) {
        let status = parse_tool_status(item, true);
        if let Some(changes) = item.get("changes").and_then(Json::as_array) {
            for (idx, change) in changes.iter().enumerate() {
                let Some(path) = change
                    .get("path")
                    .or_else(|| change.get("file_path"))
                    .and_then(Json::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let kind = change
                    .get("kind")
                    .or_else(|| change.get("action"))
                    .and_then(Json::as_str)
                    .unwrap_or("edit")
                    .to_ascii_lowercase();
                let name = match kind.as_str() {
                    "add" | "create" => "Write",
                    "delete" | "remove" => "Delete",
                    _ => "Edit",
                };
                let sub_id = format!("{item_id}-{idx}");
                self.upsert_tool(
                    &sub_id,
                    ToolActivity {
                        call_id: sub_id.clone(),
                        name: name.to_string(),
                        category: ToolCategory::Edit,
                        target: path.to_string(),
                        status,
                        description: None,
                        added: None,
                        removed: (name == "Write").then_some(0),
                        change: None,
                        duration_ms: None,
                        detail: None,
                        result: None,
                        exit_code: None,
                        args: None,
                    },
                );
            }
        } else if let Some(path) = item
            .get("path")
            .or_else(|| item.get("file_path"))
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            self.upsert_tool(
                item_id,
                ToolActivity {
                    call_id: item_id.to_string(),
                    name: "Edit".to_string(),
                    category: ToolCategory::Edit,
                    target: path.to_string(),
                    status,
                    description: None,
                    added: None,
                    removed: None,
                    change: None,
                    duration_ms: None,
                    detail: None,
                    result: None,
                    exit_code: None,
                    args: None,
                },
            );
        }
    }

    pub(super) fn upsert_mcp_tool(&mut self, item_id: &str, item: &Json, completed: bool) {
        let Some(raw_name) = item
            .get("tool")
            .or_else(|| item.get("name"))
            .or_else(|| item.pointer("/function/name"))
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        let server = item
            .get("server")
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let name = match server {
            Some(srv) if !raw_name.contains('/') && !raw_name.starts_with("mcp__") => {
                format!("{srv}/{raw_name}")
            }
            _ => raw_name.to_string(),
        };
        let status = parse_tool_status(item, completed);
        let duration_ms = item
            .get("durationMs")
            .or_else(|| item.get("duration_ms"))
            .and_then(Json::as_u64);
        self.upsert_tool(
            item_id,
            ToolActivity {
                call_id: item_id.to_string(),
                name,
                category: ToolCategory::Mcp,
                target: String::new(),
                status,
                description: None,
                added: None,
                removed: None,
                change: None,
                duration_ms,
                detail: None,
                result: None,
                exit_code: None,
                args: item.get("arguments").and_then(tool_args_summary),
            },
        );
    }

    pub(super) fn upsert_web_search_tool(&mut self, item_id: &str, item: &Json, completed: bool) {
        let Some(query) = item
            .get("query")
            .or_else(|| item.pointer("/action/query"))
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        let status = parse_tool_status(item, completed);
        self.upsert_tool(
            item_id,
            ToolActivity {
                call_id: item_id.to_string(),
                name: "WebSearch".to_string(),
                category: ToolCategory::Web,
                target: query.to_string(),
                status,
                description: None,
                added: None,
                removed: None,
                change: None,
                duration_ms: None,
                detail: None,
                result: None,
                exit_code: None,
                args: None,
            },
        );
    }

    pub(super) fn upsert_tool(&mut self, key: &str, entry: ToolActivity) {
        if let Some(&idx) = self.tool_indices.get(key) {
            self.activity.tools[idx] = entry;
        } else {
            let idx = self.activity.tools.len();
            self.tool_indices.insert(key.to_string(), idx);
            self.activity.tools.push(entry);
        }
    }
}
