use std::time::Instant;

use serde_json::Value as Json;

use super::steps::{
    extract_antigravity_step_plan, extract_tool_plan, record_antigravity_step_tool,
    upsert_antigravity_tool,
};
use crate::claude::{ToolStatus, TurnActivity};
use crate::orchestrator::console::ConsoleSink;
use crate::orchestrator::step_labels::{label_for_antigravity_step, label_for_tool};
use crate::orchestrator::turn_plan::{
    fold_claude_plan_result, plan_from_acp_notification, ClaudePlanState, TurnPlan,
};

const RESPONDING_LABEL: &str = "Respondendo…";
const THINKING_STEP_TYPES: [&str; 3] = ["thinking", "thought", "reasoning"];
const TOOL_STEP_TYPES: [&str; 5] = ["tool", "tool_use", "tool_call", "command", "web_search"];
const MIN_STEP_ELAPSED_MS: u64 = 100;

fn non_empty_str<'a>(value: Option<&'a Json>) -> Option<&'a str> {
    value.and_then(Json::as_str).filter(|s| !s.is_empty())
}

pub(super) struct LiveTurn<'a, 'c> {
    pub(super) activity: TurnActivity,
    plan_state: ClaudePlanState,
    last_at: Instant,
    console: &'a ConsoleSink<'c>,
    saw_text_delta: bool,
}

impl<'a, 'c> LiveTurn<'a, 'c> {
    pub(super) fn new(console: &'a ConsoleSink<'c>) -> Self {
        Self {
            activity: TurnActivity::default(),
            plan_state: ClaudePlanState::default(),
            last_at: Instant::now(),
            console,
            saw_text_delta: false,
        }
    }

    pub(super) fn on_line(&mut self, line: &str) {
        let now = Instant::now();
        let elapsed_ms = (now.saturating_duration_since(self.last_at).as_millis() as u64)
            .max(MIN_STEP_ELAPSED_MS);
        self.last_at = now;
        let Ok(value) = serde_json::from_str::<Json>(line.trim()) else {
            return;
        };
        if let Some(plan) = plan_from_acp_notification(&value) {
            self.publish_plan(plan);
            self.publish_activity();
            return;
        }
        if value.get("event").and_then(Json::as_str) == Some("step_update") {
            self.on_step_update(&value["step_update"], elapsed_ms);
            return;
        }
        match value.get("type").and_then(Json::as_str) {
            Some("assistant") => self.on_assistant(&value),
            Some("user") => self.on_user(&value),
            _ => {}
        }
    }

    fn publish_plan(&mut self, plan: TurnPlan) {
        self.activity.plan = (!plan.is_empty()).then_some(plan.clone());
        self.console.turn_plan(plan);
    }

    fn publish_activity(&self) {
        self.console.live_activity(self.activity.clone());
    }

    fn add_thinking_ms(&mut self, elapsed_ms: u64) {
        self.activity.thinking_ms = Some(
            self.activity
                .thinking_ms
                .unwrap_or(0)
                .saturating_add(elapsed_ms),
        );
    }

    fn on_step_update(&mut self, step: &Json, elapsed_ms: u64) {
        let step_type = step.get("step_type").and_then(Json::as_str).unwrap_or("");
        if THINKING_STEP_TYPES.contains(&step_type) {
            self.on_thinking(step, elapsed_ms);
        } else if TOOL_STEP_TYPES.contains(&step_type) {
            self.on_tool_step(step, step_type);
        } else if step_type == "agent_response" {
            self.on_agent_response(step, elapsed_ms);
        }
    }

    fn on_thinking(&mut self, step: &Json, elapsed_ms: u64) {
        let delta = non_empty_str(step.get("text_delta").or_else(|| step.get("text")));
        if let Some(delta) = delta {
            match &mut self.activity.thinking_text {
                Some(existing) => existing.push_str(delta),
                None => self.activity.thinking_text = Some(delta.to_string()),
            }
        }
        self.add_thinking_ms(elapsed_ms);
        self.activity.current_step_label = None;
        self.publish_activity();
    }

    fn on_tool_step(&mut self, step: &Json, step_type: &str) {
        if let Some(plan) = extract_antigravity_step_plan(&mut self.plan_state, step) {
            self.publish_plan(plan);
        }
        record_antigravity_step_tool(&mut self.activity, step, step_type);
        self.activity.current_step_label = label_for_antigravity_step(step);
        self.publish_activity();
    }

    fn on_agent_response(&mut self, step: &Json, elapsed_ms: u64) {
        if let Some(delta) = non_empty_str(step.get("text_delta")) {
            self.saw_text_delta = true;
            self.console.reply_delta(delta);
        }
        let active = step.get("state").and_then(Json::as_str) == Some("ACTIVE");
        if active && non_empty_str(step.get("text_delta")).is_some() {
            self.add_thinking_ms(elapsed_ms);
            self.activity.current_step_label = Some(RESPONDING_LABEL.to_string());
            self.publish_activity();
        }
    }

    fn on_assistant(&mut self, value: &Json) {
        let Some(blocks) = value.pointer("/message/content").and_then(Json::as_array) else {
            return;
        };
        let mut updated = false;
        for block in blocks {
            match block.get("type").and_then(Json::as_str) {
                Some("tool_use") => {
                    self.on_tool_use_block(block);
                    updated = true;
                }
                Some("text") if !self.saw_text_delta => {
                    if let Some(text) = non_empty_str(block.get("text")) {
                        self.console.reply_block(text);
                    }
                }
                _ => {}
            }
        }
        if updated {
            self.publish_activity();
        }
    }

    fn on_tool_use_block(&mut self, block: &Json) {
        let call_id = block.get("id").and_then(Json::as_str).unwrap_or("");
        let name = block.get("name").and_then(Json::as_str).unwrap_or("");
        if let Some(plan) = extract_tool_plan(&mut self.plan_state, call_id, name, &block["input"])
        {
            self.publish_plan(plan);
        }
        upsert_antigravity_tool(
            &mut self.activity,
            call_id,
            name,
            &block["input"],
            ToolStatus::Running,
            None,
        );
        self.activity.current_step_label = label_for_tool(name, &block["input"]);
    }

    fn on_user(&mut self, value: &Json) {
        let Some(blocks) = value.pointer("/message/content").and_then(Json::as_array) else {
            return;
        };
        let outcome = value.get("tool_use_result");
        for block in blocks
            .iter()
            .filter(|b| b.get("type").and_then(Json::as_str) == Some("tool_result"))
        {
            if let Some(id) = block.get("tool_use_id").and_then(Json::as_str) {
                self.on_tool_result(id, block, outcome);
            }
        }
    }

    fn on_tool_result(&mut self, id: &str, block: &Json, outcome: Option<&Json>) {
        let is_error = block.get("is_error").and_then(Json::as_bool) == Some(true);
        let result_text = block
            .get("content")
            .and_then(Json::as_str)
            .map(str::to_string)
            .or_else(|| block.get("content").map(|v| v.to_string()));
        if let Some(existing) = self
            .activity
            .tools
            .iter_mut()
            .find(|tool| tool.call_id == id)
        {
            existing.status = if is_error {
                ToolStatus::Failed
            } else {
                ToolStatus::Ok
            };
            if result_text.is_some() {
                existing.result = result_text;
            }
            self.publish_activity();
        }
        let plan = fold_claude_plan_result(
            &mut self.plan_state,
            id,
            block.get("content"),
            outcome,
            is_error,
        );
        if let Some(plan) = plan {
            self.publish_plan(plan);
            self.publish_activity();
        }
    }
}
