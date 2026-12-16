use super::model::{TurnPlan, TurnPlanStep, TurnPlanStepStatus, MAX_TURN_PLAN_STEPS};
use super::normalize::{first_non_empty_str, parse_step_status, value_as_id};
use serde_json::Value;

// ==========================================
// 2. Extrator Codex (`turn/plan/updated` e itens `todo_list`/`plan`)
// ==========================================

pub fn plan_from_codex_notification(value: &Value) -> Option<TurnPlan> {
    let payload = if let Some(method) = value.get("method").and_then(Value::as_str) {
        if !method.eq_ignore_ascii_case("turn/plan/updated") {
            return None;
        }
        value.get("params")?
    } else if let Some(kind) = value.get("type").and_then(Value::as_str) {
        match kind {
            "turn/plan/updated" | "turn.plan.updated" | "plan.updated" => {
                value.get("params").unwrap_or(value)
            }
            "item.started" | "item.updated" | "item.completed" => {
                let item = value.get("item")?;
                let item_type = item.get("type").and_then(Value::as_str).unwrap_or("");
                if !matches!(item_type, "todo_list" | "plan") {
                    return None;
                }
                item
            }
            _ => return None,
        }
    } else if value.get("plan").is_some() || value.get("steps").is_some() {
        value
    } else {
        return None;
    };

    let raw_steps = payload
        .get("plan")
        .or_else(|| payload.get("steps"))
        .or_else(|| payload.get("items"))
        .and_then(Value::as_array)?;

    let explanation = first_non_empty_str(&[payload.get("explanation")]).map(str::to_string);
    let mut steps = Vec::with_capacity(raw_steps.len().min(MAX_TURN_PLAN_STEPS));
    for (idx, entry) in raw_steps.iter().enumerate() {
        let Some(text) = first_non_empty_str(&[
            entry.get("step"),
            entry.get("text"),
            entry.get("content"),
            entry.get("title"),
        ]) else {
            continue;
        };
        let active_text = first_non_empty_str(&[
            entry.get("activeText"),
            entry.get("active_text"),
            entry.get("activeForm"),
            entry.get("active_form"),
        ])
        .map(str::to_string);
        let id = value_as_id(entry.get("id")).unwrap_or_else(|| format!("step-{}", idx + 1));
        let status = parse_step_status(entry.get("status").and_then(Value::as_str))
            .or_else(|| {
                entry.get("completed").and_then(Value::as_bool).map(|done| {
                    if done {
                        TurnPlanStepStatus::Completed
                    } else {
                        TurnPlanStepStatus::Pending
                    }
                })
            })
            .unwrap_or(TurnPlanStepStatus::Pending);
        steps.push(TurnPlanStep {
            id,
            text: text.to_string(),
            active_text,
            status,
        });
    }

    Some(TurnPlan { explanation, steps }.normalize())
}
