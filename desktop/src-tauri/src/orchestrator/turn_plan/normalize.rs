use super::model::{
    TurnPlan, TurnPlanStep, TurnPlanStepStatus, MAX_PLAN_EXPLANATION_CHARS, MAX_PLAN_STEP_ID_CHARS,
    MAX_PLAN_STEP_TEXT_CHARS, MAX_TURN_PLAN_STEPS,
};
use serde_json::Value;
use std::collections::HashSet;

pub fn normalize_turn_plan(plan: TurnPlan) -> TurnPlan {
    let explanation = plan
        .explanation
        .as_deref()
        .and_then(|text| clean_text(text, MAX_PLAN_EXPLANATION_CHARS));

    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut normalized_steps: Vec<TurnPlanStep> =
        Vec::with_capacity(plan.steps.len().min(MAX_TURN_PLAN_STEPS));

    for step in plan.steps {
        if normalized_steps.len() >= MAX_TURN_PLAN_STEPS {
            break;
        }
        let Some(text) = clean_text(&step.text, MAX_PLAN_STEP_TEXT_CHARS) else {
            continue;
        };
        let active_text = step
            .active_text
            .as_deref()
            .and_then(|value| clean_text(value, MAX_PLAN_STEP_TEXT_CHARS));
        let fallback_index = normalized_steps.len() + 1;
        let base_id = clean_id(&step.id).unwrap_or_else(|| format!("step-{fallback_index}"));
        let unique_id = deduplicate_id(&base_id, &mut seen_ids);
        normalized_steps.push(TurnPlanStep {
            id: unique_id,
            text,
            active_text,
            status: step.status,
        });
    }

    TurnPlan {
        explanation,
        steps: normalized_steps,
    }
}

pub(super) fn clean_text(raw: &str, max_chars: usize) -> Option<String> {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(truncate_chars(trimmed, max_chars))
}

pub(super) fn clean_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(truncate_chars(trimmed, MAX_PLAN_STEP_ID_CHARS))
}

pub(super) fn truncate_chars(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

pub(super) fn deduplicate_id(base: &str, seen: &mut HashSet<String>) -> String {
    if seen.insert(base.to_string()) {
        return base.to_string();
    }
    let mut suffix: usize = 2;
    loop {
        let tag = format!("-{suffix}");
        let max_prefix = MAX_PLAN_STEP_ID_CHARS.saturating_sub(tag.len());
        let prefix: String = base.chars().take(max_prefix).collect();
        let candidate = format!("{prefix}{tag}");
        if seen.insert(candidate.clone()) {
            return candidate;
        }
        suffix += 1;
    }
}

pub(super) fn parse_step_status(raw: Option<&str>) -> Option<TurnPlanStepStatus> {
    let lower = raw?.trim().to_ascii_lowercase();
    match lower.as_str() {
        "pending" | "todo" | "not_started" | "queued" | "open" => Some(TurnPlanStepStatus::Pending),
        "in_progress" | "inprogress" | "in-progress" | "running" | "active" | "working" => {
            Some(TurnPlanStepStatus::InProgress)
        }
        "completed" | "complete" | "done" | "finished" => Some(TurnPlanStepStatus::Completed),
        _ => None,
    }
}

pub(super) fn value_as_id(value: Option<&Value>) -> Option<String> {
    let value = value?;
    match value {
        Value::String(text) => clean_id(text),
        Value::Number(num) => clean_id(&num.to_string()),
        _ => None,
    }
}

pub(super) fn first_non_empty_str<'a>(values: &[Option<&'a Value>]) -> Option<&'a str> {
    values
        .iter()
        .flatten()
        .filter_map(|v| v.as_str())
        .map(str::trim)
        .find(|s| !s.is_empty())
}
