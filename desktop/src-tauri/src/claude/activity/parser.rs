use super::diff::{change_of, patch_change, patch_counts, written_lines};
use super::model::{ToolActivity, ToolCategory, ToolDetail, ToolStatus, TurnActivity};
use super::results::{
    capped_read, command_exit_code, command_result_tail, entry_detail, result_detail, result_text,
    total_lines,
};
use super::subject::{
    category_of, clean, cut, description_of, target_of, tool_args_summary, MCP_PREFIX,
};
use crate::orchestrator::turn_plan::fold_claude_plan_call;
use crate::orchestrator::turn_plan::fold_claude_plan_result;
use crate::orchestrator::turn_plan::ClaudePlanState;
use crate::orchestrator::turn_plan::TurnPlan;
use serde_json::Value;
use std::collections::HashMap;
use std::time::Instant;

pub(super) const DELEGATION_COMMAND: &str = "maestri ask";

pub(super) const TOOL_RESULT_BLOCK: &str = "tool_result";

pub(super) const TOOL_USE_BLOCK: &str = "tool_use";

pub(super) const THINKING_SEPARATOR: &str = "\n\n";

pub(super) const THINKING_BLOCKS: [&str; 2] = ["thinking", "redacted_thinking"];

pub(super) const USER_KIND: &str = "user";

pub(super) const ASSISTANT_KIND: &str = "assistant";

pub(super) const MIN_CLOCK_THINKING_MS: u64 = 1000;

pub(super) const MAX_TOOLS: usize = 100;

pub(super) struct OpenTool {
    index: usize,
    started_at: Instant,
    patchable: bool,
}

pub(in crate::claude) struct ActivityParser {
    last_line_at: Instant,
    thinking_ms: Option<u64>,
    thinking_text: Option<String>,
    tools: Vec<ToolActivity>,
    current_step_label: Option<String>,
    plan_state: ClaudePlanState,
    plan: Option<TurnPlan>,
    open: HashMap<String, OpenTool>,
}

impl ActivityParser {
    pub(in crate::claude) fn new(now: Instant) -> Self {
        Self {
            last_line_at: now,
            thinking_ms: None,
            thinking_text: None,
            tools: Vec::new(),
            current_step_label: None,
            plan_state: ClaudePlanState::default(),
            plan: None,
            open: HashMap::new(),
        }
    }

    // Devolve true quando a linha abriu/fechou uma ferramenta ou atualizou o thinking ao vivo.
    pub(in crate::claude) fn push_line(&mut self, line: &[u8], now: Instant) -> bool {
        let since_last_line = now.saturating_duration_since(self.last_line_at);
        self.last_line_at = now;
        let Ok(value) = serde_json::from_slice::<Value>(line) else {
            return false;
        };
        match value["type"].as_str() {
            Some(ASSISTANT_KIND) => self.assistant(&value, since_last_line.as_millis() as u64, now),
            Some(USER_KIND) => self.user(&value, now),
            Some("system") if value["subtype"].as_str() == Some("thinking_tokens") => {
                let spent = value["thinking_duration_ms"].as_u64().unwrap_or(0);
                self.thinking_ms = Some(self.thinking_ms.unwrap_or(0).saturating_add(spent));
                true
            }
            _ => false,
        }
    }

    pub(in crate::claude) fn snapshot(&self) -> TurnActivity {
        TurnActivity {
            thinking_ms: self.thinking_ms,
            thinking_text: self.thinking_text.clone(),
            tools: self.tools.clone(),
            current_step_label: self.current_step_label.clone(),
            plan: self.plan.clone(),
            user_reply: None,
            partial_text: None,
        }
    }

    pub(in crate::claude) fn finish(self) -> TurnActivity {
        TurnActivity {
            thinking_ms: self.thinking_ms,
            thinking_text: self.thinking_text,
            tools: self.tools,
            current_step_label: None,
            plan: self.plan,
            user_reply: None,
            partial_text: None,
        }
    }

    fn assistant(&mut self, line: &Value, since_last_line_ms: u64, now: Instant) -> bool {
        let Some(blocks) = line["message"]["content"].as_array() else {
            return false;
        };
        let mut thought = false;
        let mut opened = false;
        let mut thinking_texts: Vec<&str> = Vec::new();
        for block in blocks {
            match block["type"].as_str() {
                Some(kind) if THINKING_BLOCKS.contains(&kind) => {
                    thought = true;
                    thinking_texts
                        .extend(block["thinking"].as_str().filter(|text| !text.is_empty()));
                }
                Some(TOOL_USE_BLOCK) => opened |= self.start_tool(block, now),
                _ => {}
            }
        }
        let mut changed = opened;
        if thought {
            let spent = line["thinking_duration_ms"]
                .as_u64()
                .unwrap_or_else(|| since_last_line_ms.max(MIN_CLOCK_THINKING_MS));
            self.thinking_ms = Some(self.thinking_ms.unwrap_or(0).saturating_add(spent));
            if !opened && self.open.is_empty() {
                self.current_step_label = None;
            }
            changed = true;
        }
        if !thinking_texts.is_empty() {
            self.append_thinking(&thinking_texts.join(THINKING_SEPARATOR));
            changed = true;
        }
        changed
    }

    fn append_thinking(&mut self, text: &str) {
        match &mut self.thinking_text {
            Some(existing) => {
                existing.push_str(THINKING_SEPARATOR);
                existing.push_str(text);
            }
            None => self.thinking_text = Some(text.to_string()),
        }
    }

    fn start_tool(&mut self, block: &Value, now: Instant) -> bool {
        let Some(call_id) = block["id"].as_str() else {
            return false;
        };
        if self.tools.iter().any(|tool| tool.call_id == call_id) {
            return false;
        }
        let name = block["name"].as_str().unwrap_or_default();
        let input = &block["input"];
        let plan_changed =
            if let Some(plan) = fold_claude_plan_call(&mut self.plan_state, call_id, name, input) {
                self.plan = (!plan.is_empty()).then_some(plan);
                true
            } else {
                false
            };
        if self.tools.len() >= MAX_TOOLS {
            return plan_changed;
        }
        let category = category_of(name, input);
        let (added, removed) = written_lines(name, input);
        let change = change_of(name, input);
        self.current_step_label = crate::orchestrator::step_labels::label_for_tool(name, input);
        self.open.insert(
            call_id.to_string(),
            OpenTool {
                index: self.tools.len(),
                started_at: now,
                patchable: matches!(name.to_ascii_lowercase().as_str(), "edit" | "multiedit"),
            },
        );
        self.tools.push(ToolActivity {
            call_id: cut(call_id),
            name: clean(name),
            category,
            target: clean(&target_of(name, input)),
            status: ToolStatus::Running,
            description: description_of(category, input),
            added,
            removed,
            change,
            duration_ms: None,
            detail: entry_detail(name, input),
            result: None,
            exit_code: None,
            args: name
                .starts_with(MCP_PREFIX)
                .then(|| tool_args_summary(input))
                .flatten(),
        });
        true
    }

    fn user(&mut self, line: &Value, now: Instant) -> bool {
        let Some(blocks) = line["message"]["content"].as_array() else {
            return false;
        };
        let results: Vec<&Value> = blocks
            .iter()
            .filter(|block| block["type"].as_str() == Some(TOOL_RESULT_BLOCK))
            .collect();
        // O structuredPatch e o tool_use_result ficam na linha, não no bloco: só valem com um único resultado.
        let outcome = match results.as_slice() {
            [_] => Some(&line["tool_use_result"]),
            _ => None,
        };
        let patch = outcome.and_then(|outcome| patch_counts(&outcome["structuredPatch"]));
        let mut patched = outcome.and_then(|outcome| patch_change(&outcome["structuredPatch"]));
        let mut closed = false;
        for result in results {
            let tool_use_id = result["tool_use_id"].as_str();
            let is_error = result["is_error"].as_bool() == Some(true);
            if let Some(id) = tool_use_id {
                if let Some(plan) = fold_claude_plan_result(
                    &mut self.plan_state,
                    id,
                    result.get("content"),
                    outcome,
                    is_error,
                ) {
                    self.plan = (!plan.is_empty()).then_some(plan);
                    closed = true;
                }
            }
            let Some(open) = tool_use_id.and_then(|id| self.open.remove(id)) else {
                continue;
            };
            closed = true;
            let tool = &mut self.tools[open.index];
            tool.duration_ms =
                Some(now.saturating_duration_since(open.started_at).as_millis() as u64);
            if is_error {
                tool.status = ToolStatus::Failed;
                tool.added = None;
                tool.removed = None;
                tool.change = None;
                if tool.category == ToolCategory::Command {
                    tool.result = command_result_tail(&result["content"]);
                    tool.exit_code = outcome.and_then(command_exit_code);
                }
                if !matches!(tool.detail, Some(ToolDetail::AppCommand { .. })) {
                    tool.detail = None;
                }
                continue;
            }
            tool.status = ToolStatus::Ok;
            if tool.target.starts_with(DELEGATION_COMMAND) {
                tool.result = result_text(&result["content"]);
            } else if tool.category == ToolCategory::Command {
                tool.result = command_result_tail(&result["content"]);
                tool.exit_code = outcome.and_then(command_exit_code).or(Some(0));
            }
            if let (true, Some((added, removed))) = (open.patchable, patch) {
                tool.added = Some(added);
                tool.removed = Some(removed);
            }
            if let (true, Some(change)) = (open.patchable, patched.take()) {
                tool.change = Some(change);
            }
            tool.detail = capped_read(tool.detail.take(), outcome.and_then(total_lines));
            if let Some(detail) = outcome.and_then(|outcome| result_detail(&tool.name, outcome)) {
                tool.detail = Some(detail);
            }
        }
        closed
    }
}
