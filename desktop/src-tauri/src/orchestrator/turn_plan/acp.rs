use super::model::{TurnPlan, TurnPlanStep, TurnPlanStepStatus, MAX_TURN_PLAN_STEPS};
use super::normalize::{first_non_empty_str, parse_step_status, value_as_id};
use serde_json::Value;

// ==========================================
// 3. Extrator OpenCode e Gemini (ACP `plan` e eventos compatíveis)
// ==========================================

pub fn plan_from_acp_entries(entries: &[Value]) -> TurnPlan {
    plan_from_acp_entries_with_explanation(entries, None)
}

pub fn plan_from_acp_entries_with_explanation(
    entries: &[Value],
    explanation: Option<&str>,
) -> TurnPlan {
    let mut steps = Vec::with_capacity(entries.len().min(MAX_TURN_PLAN_STEPS));
    for (idx, entry) in entries.iter().enumerate() {
        let Some(text) = first_non_empty_str(&[
            entry.get("content"),
            entry.get("text"),
            entry.get("title"),
            entry.get("step"),
            entry.get("subject"),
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
            .unwrap_or(TurnPlanStepStatus::Pending);
        steps.push(TurnPlanStep {
            id,
            text: text.to_string(),
            active_text,
            status,
        });
    }
    TurnPlan {
        explanation: explanation.map(str::to_string),
        steps,
    }
    .normalize()
}

/// Extrai um `TurnPlan` de notificações ACP (`session/update` com `sessionUpdate: "plan"`)
/// ou eventos de plano compatíveis emitidos por OpenCode e Antigravity/Gemini.
pub fn plan_from_acp_notification(value: &Value) -> Option<TurnPlan> {
    // 1. ACP JSON-RPC padrão: { "method": "session/update", "params": { "update": { "sessionUpdate": "plan", "entries": [...] } } }
    if let Some(update) = value
        .pointer("/params/update")
        .or_else(|| value.get("update"))
    {
        let update_kind = update
            .get("sessionUpdate")
            .or_else(|| update.get("session_update"))
            .or_else(|| update.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if update_kind.eq_ignore_ascii_case("plan") {
            let entries = update
                .get("entries")
                .or_else(|| update.get("steps"))
                .and_then(Value::as_array)?;
            let explanation = first_non_empty_str(&[update.get("explanation")]);
            return Some(plan_from_acp_entries_with_explanation(entries, explanation));
        }
    }

    // 2. Evento direto: { "type": "plan", "entries": [...] } ou { "part": { "type": "plan", "entries": [...] } }
    let kind = value.get("type").and_then(Value::as_str).unwrap_or("");
    let part = value.get("part");
    let part_kind = part
        .and_then(|p| p.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if kind.eq_ignore_ascii_case("plan") || part_kind.eq_ignore_ascii_case("plan") {
        let container = if part_kind.eq_ignore_ascii_case("plan") {
            part?
        } else {
            value
        };
        let entries = container
            .get("entries")
            .or_else(|| container.get("steps"))
            .or_else(|| container.get("plan"))
            .and_then(Value::as_array)?;
        let explanation = first_non_empty_str(&[container.get("explanation")]);
        return Some(plan_from_acp_entries_with_explanation(entries, explanation));
    }

    // 3. Antigravity stream-json: { "event": "step_update", "step_update": { "step_type": "plan", "steps" | "entries": [...] } }
    if value.get("event").and_then(Value::as_str) == Some("step_update") {
        let step = value.get("step_update")?;
        let step_type = step.get("step_type").and_then(Value::as_str).unwrap_or("");
        if step_type.eq_ignore_ascii_case("plan") {
            let entries = step
                .get("entries")
                .or_else(|| step.get("steps"))
                .or_else(|| step.get("plan"))
                .and_then(Value::as_array)?;
            let explanation = first_non_empty_str(&[step.get("explanation")]);
            return Some(plan_from_acp_entries_with_explanation(entries, explanation));
        }
    }

    None
}
