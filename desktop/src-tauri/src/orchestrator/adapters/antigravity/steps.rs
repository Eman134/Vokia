use serde_json::Value as Json;

use crate::claude::{
    tool_args_summary, unwrap_mcp_proxy, ToolActivity, ToolCategory, ToolStatus, TurnActivity,
};

pub(super) fn extract_antigravity_step_plan(
    state: &mut crate::orchestrator::turn_plan::ClaudePlanState,
    step: &Json,
) -> Option<crate::orchestrator::turn_plan::TurnPlan> {
    let (call_id, name, input) = extract_antigravity_step_tool(step)?;
    extract_tool_plan(state, &call_id, name, &input)
}

pub(super) fn extract_antigravity_step_tool(step: &Json) -> Option<(String, &str, Json)> {
    let name = step
        .get("tool_name")
        .or_else(|| step.get("name"))
        .or_else(|| step.get("tool"))
        .or_else(|| step.pointer("/tool_info/name"))
        .or_else(|| step.pointer("/tool_call/name"))
        .or_else(|| step.pointer("/tool_use/name"))
        .and_then(Json::as_str)?;
    let call_id = step
        .get("tool_call_id")
        .or_else(|| step.get("id"))
        .and_then(Json::as_str)
        .map(str::to_string)
        .or_else(|| {
            step.get("step_index")
                .and_then(Json::as_u64)
                .map(|idx| format!("step-{idx}"))
        })
        .unwrap_or_default();
    let raw_input = step
        .get("tool_input")
        .or_else(|| step.get("input"))
        .or_else(|| step.get("arguments"))
        .or_else(|| step.get("args"))
        .or_else(|| step.pointer("/tool_info/parameters"))
        .or_else(|| step.pointer("/tool_info/input"))
        .or_else(|| step.pointer("/tool_call/input"))
        .or_else(|| step.pointer("/tool_call/arguments"))
        .or_else(|| step.pointer("/tool_use/input"));
    let parsed_string = raw_input
        .and_then(Json::as_str)
        .and_then(|s| serde_json::from_str::<Json>(s).ok());
    let input = parsed_string
        .or_else(|| raw_input.cloned())
        .unwrap_or(Json::Null);
    Some((call_id, name, input))
}

pub(super) fn record_antigravity_step_tool(
    activity: &mut TurnActivity,
    step: &Json,
    step_type: &str,
) {
    let status_raw = step
        .get("status")
        .or_else(|| step.get("state"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let status = match status_raw.as_str() {
        "active" | "running" | "in_progress" | "pending" => ToolStatus::Running,
        "completed" | "done" | "ok" | "success" => ToolStatus::Ok,
        "failed" | "error" => ToolStatus::Failed,
        _ => ToolStatus::Ok,
    };
    let result = step
        .get("output")
        .or_else(|| step.get("result"))
        .or_else(|| step.pointer("/tool_info/output"))
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| Some(v.to_string()))
        });

    if let Some((call_id, name, input)) = extract_antigravity_step_tool(step) {
        upsert_antigravity_tool(activity, &call_id, name, &input, status, result);
        return;
    }
    if step_type == "command" {
        if let Some(cmd) = step.get("command").and_then(Json::as_str) {
            let call_id = step.get("id").and_then(Json::as_str).unwrap_or("");
            upsert_antigravity_tool(
                activity,
                call_id,
                "run_command",
                &serde_json::json!({ "command": cmd }),
                status,
                result,
            );
        }
    } else if step_type == "web_search" {
        if let Some(query) = step.get("query").and_then(Json::as_str) {
            let call_id = step.get("id").and_then(Json::as_str).unwrap_or("");
            upsert_antigravity_tool(
                activity,
                call_id,
                "web_search",
                &serde_json::json!({ "query": query }),
                status,
                result,
            );
        }
    }
}

pub(super) fn upsert_antigravity_tool(
    activity: &mut TurnActivity,
    call_id: &str,
    name: &str,
    input: &Json,
    status: ToolStatus,
    result: Option<String>,
) {
    let proxied = unwrap_mcp_proxy(name, input);
    let (name, input) = match &proxied {
        Some((real_name, arguments)) => (real_name.as_str(), arguments),
        None => (name, input),
    };
    let lower = name.to_ascii_lowercase();
    let category = if lower.starts_with("mcp__vokia__") {
        ToolCategory::App
    } else if lower.starts_with("mcp__") {
        ToolCategory::Mcp
    } else if lower.contains("command") || lower == "bash" || lower == "shell" {
        ToolCategory::Command
    } else if lower.contains("edit") || lower.contains("write") {
        ToolCategory::Edit
    } else if lower.contains("read") {
        ToolCategory::Read
    } else if lower.contains("list") || lower == "glob" {
        ToolCategory::List
    } else if lower.contains("web") {
        ToolCategory::Web
    } else if lower.contains("grep") || lower.contains("search") {
        ToolCategory::Search
    } else {
        ToolCategory::Other
    };
    let target = input
        .get("command")
        .or_else(|| input.get("CommandLine"))
        .or_else(|| input.get("file_path"))
        .or_else(|| input.get("path"))
        .or_else(|| input.get("Path"))
        .or_else(|| input.get("TargetFile"))
        .or_else(|| input.get("query"))
        .or_else(|| input.get("url"))
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(name)
        .to_string();

    if !call_id.is_empty() {
        if let Some(existing) = activity.tools.iter_mut().find(|t| t.call_id == call_id) {
            existing.status = status;
            if result.is_some() {
                existing.result = result;
            }
            return;
        }
    }
    activity.tools.push(ToolActivity {
        call_id: if call_id.is_empty() {
            format!("agy-{}", activity.tools.len() + 1)
        } else {
            call_id.to_string()
        },
        name: name.to_string(),
        category,
        target,
        status,
        description: None,
        added: None,
        removed: None,
        change: None,
        duration_ms: None,
        detail: None,
        result,
        exit_code: None,
        args: matches!(category, ToolCategory::Mcp | ToolCategory::App)
            .then(|| tool_args_summary(input))
            .flatten(),
    });
}

pub(super) fn extract_tool_plan(
    state: &mut crate::orchestrator::turn_plan::ClaudePlanState,
    call_id: &str,
    name: &str,
    input: &Json,
) -> Option<crate::orchestrator::turn_plan::TurnPlan> {
    if name.eq_ignore_ascii_case("update_steps") {
        let steps = input.get("steps").and_then(Json::as_array)?;
        let plan = crate::orchestrator::turn_plan::plan_from_acp_entries(steps);
        return (!plan.is_empty()).then_some(plan);
    }
    crate::orchestrator::turn_plan::fold_claude_plan_call(state, call_id, name, input)
}
