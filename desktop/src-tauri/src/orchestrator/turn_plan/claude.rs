use super::model::{
    TurnPlan, TurnPlanStep, TurnPlanStepStatus, MAX_PLAN_STEP_ID_CHARS, MAX_PLAN_STEP_TEXT_CHARS,
    MAX_TURN_PLAN_STEPS,
};
use super::normalize::{
    clean_id, first_non_empty_str, parse_step_status, truncate_chars, value_as_id,
};
use serde_json::Value;
use std::collections::HashMap;

// ==========================================
// 1. Extrator Claude (TodoWrite, TaskCreate, TaskUpdate + tool_result)
// ==========================================

#[derive(Clone, Debug, Default)]
pub struct ClaudePlanState {
    explanation: Option<String>,
    steps: Vec<TurnPlanStep>,
    /// Mapeia `tool_use_id` de um `TaskCreate` para o ID temporário atribuído antes do `tool_result`.
    pending_creates: HashMap<String, String>,
    temp_seq: u64,
}

impl ClaudePlanState {
    /// Remove etapas concluídas ao iniciar um novo turno preservando pendentes/em andamento.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn begin_new_turn(&mut self) {
        self.steps
            .retain(|step| step.status != TurnPlanStepStatus::Completed);
        self.pending_creates.clear();
    }

    pub fn snapshot(&self) -> TurnPlan {
        TurnPlan {
            explanation: self.explanation.clone(),
            steps: self.steps.clone(),
        }
        .normalize()
    }

    fn next_temp_id(&mut self, call_id: &str) -> String {
        let trimmed = call_id.trim();
        if !trimmed.is_empty() {
            return truncate_chars(&format!("temp:{trimmed}"), MAX_PLAN_STEP_ID_CHARS);
        }
        self.temp_seq += 1;
        format!("temp-{}", self.temp_seq)
    }
}

/// Processa chamadas de ferramenta de plano do Claude (`TodoWrite`, `TaskCreate`, `TaskUpdate`).
/// Devolve `Some(TurnPlan)` normalizado sempre que o plano mudar.
pub fn fold_claude_plan_call(
    state: &mut ClaudePlanState,
    call_id: &str,
    tool_name: &str,
    input: &Value,
) -> Option<TurnPlan> {
    match tool_name.trim().to_ascii_lowercase().as_str() {
        "todowrite" | "todo_write" => fold_claude_todo_write(state, input),
        "taskcreate" | "task_create" => fold_claude_task_create(state, call_id, input),
        "taskupdate" | "task_update" => fold_claude_task_update(state, input),
        _ => None,
    }
}

pub(super) fn fold_claude_todo_write(
    state: &mut ClaudePlanState,
    input: &Value,
) -> Option<TurnPlan> {
    let todos = input
        .get("todos")
        .or_else(|| input.get("steps"))
        .and_then(Value::as_array)?;
    let explanation = first_non_empty_str(&[input.get("explanation")]).map(str::to_string);
    let mut steps = Vec::with_capacity(todos.len().min(MAX_TURN_PLAN_STEPS));
    for (idx, item) in todos.iter().enumerate() {
        let Some(text) = first_non_empty_str(&[
            item.get("content"),
            item.get("text"),
            item.get("subject"),
            item.get("step"),
        ]) else {
            continue;
        };
        let active_text = first_non_empty_str(&[
            item.get("activeForm"),
            item.get("activeText"),
            item.get("active_form"),
            item.get("active_text"),
        ])
        .map(str::to_string);
        let id = value_as_id(item.get("id")).unwrap_or_else(|| format!("step-{}", idx + 1));
        let status = parse_step_status(item.get("status").and_then(Value::as_str))
            .unwrap_or(TurnPlanStepStatus::Pending);
        steps.push(TurnPlanStep {
            id,
            text: text.to_string(),
            active_text,
            status,
        });
    }
    state.explanation = explanation;
    state.steps = steps;
    state.pending_creates.clear();
    Some(state.snapshot())
}

pub(super) fn fold_claude_task_create(
    state: &mut ClaudePlanState,
    call_id: &str,
    input: &Value,
) -> Option<TurnPlan> {
    let text = first_non_empty_str(&[
        input.get("subject"),
        input.get("content"),
        input.get("text"),
        input.get("title"),
    ])?;
    let active_text = first_non_empty_str(&[
        input.get("activeForm"),
        input.get("activeText"),
        input.get("active_form"),
        input.get("active_text"),
    ])
    .map(str::to_string);
    let status = parse_step_status(input.get("status").and_then(Value::as_str))
        .unwrap_or(TurnPlanStepStatus::Pending);
    let temp_id = value_as_id(input.get("id")).unwrap_or_else(|| state.next_temp_id(call_id));
    if !call_id.trim().is_empty() {
        state
            .pending_creates
            .insert(call_id.trim().to_string(), temp_id.clone());
    }
    state.steps.push(TurnPlanStep {
        id: temp_id,
        text: text.to_string(),
        active_text,
        status,
    });
    Some(state.snapshot())
}

pub(super) fn fold_claude_task_update(
    state: &mut ClaudePlanState,
    input: &Value,
) -> Option<TurnPlan> {
    let task_id = value_as_id(
        input
            .get("taskId")
            .or_else(|| input.get("task_id"))
            .or_else(|| input.get("id")),
    )?;
    let raw_status = input.get("status").and_then(Value::as_str).map(str::trim);
    let is_deleted = raw_status.is_some_and(|s| s.eq_ignore_ascii_case("deleted"));

    if is_deleted {
        let before = state.steps.len();
        state.steps.retain(|step| step.id != task_id);
        return (state.steps.len() != before).then(|| state.snapshot());
    }

    let next_status = parse_step_status(raw_status);
    let next_text = first_non_empty_str(&[
        input.get("subject"),
        input.get("content"),
        input.get("text"),
        input.get("title"),
    ]);
    let next_active = first_non_empty_str(&[
        input.get("activeForm"),
        input.get("activeText"),
        input.get("active_form"),
        input.get("active_text"),
    ]);

    if let Some(step) = state.steps.iter_mut().find(|step| step.id == task_id) {
        let mut changed = false;
        if let Some(status) = next_status {
            if step.status != status {
                step.status = status;
                changed = true;
            }
        }
        if let Some(text) = next_text {
            let trimmed = truncate_chars(text, MAX_PLAN_STEP_TEXT_CHARS);
            if step.text != trimmed {
                step.text = trimmed;
                changed = true;
            }
        }
        if let Some(active) = next_active {
            let trimmed = Some(truncate_chars(active, MAX_PLAN_STEP_TEXT_CHARS));
            if step.active_text != trimmed {
                step.active_text = trimmed;
                changed = true;
            }
        }
        return changed.then(|| state.snapshot());
    }

    // Tarefa criada em turno anterior que chegou via TaskUpdate com texto: incorpora no plano vivo.
    let text = next_text?;
    state.steps.push(TurnPlanStep {
        id: task_id,
        text: text.to_string(),
        active_text: next_active.map(str::to_string),
        status: next_status.unwrap_or(TurnPlanStepStatus::Pending),
    });
    Some(state.snapshot())
}

/// Processa o `tool_result` correspondente a um `TaskCreate` para remapear o ID temporário
/// ao ID definitivo retornado pelo Claude (ou remover a etapa temporária se houve erro).
pub fn fold_claude_plan_result(
    state: &mut ClaudePlanState,
    tool_use_id: &str,
    result_content: Option<&Value>,
    tool_use_result: Option<&Value>,
    is_error: bool,
) -> Option<TurnPlan> {
    let temp_id = state.pending_creates.remove(tool_use_id.trim())?;
    if is_error {
        let before = state.steps.len();
        state.steps.retain(|step| step.id != temp_id);
        return (state.steps.len() != before).then(|| state.snapshot());
    }
    let definitive_id = extract_claude_task_id(tool_use_result, result_content)?;
    if definitive_id == temp_id {
        return None;
    }
    let idx = state.steps.iter().position(|step| step.id == temp_id)?;
    // Se já existir outra etapa com esse ID definitivo (ex.: TaskUpdate chegou antes), funde preservando a ordem.
    if let Some(existing_idx) = state.steps.iter().position(|step| step.id == definitive_id) {
        if existing_idx != idx {
            let updated = state.steps.remove(existing_idx);
            let target_idx = if existing_idx < idx { idx - 1 } else { idx };
            if let Some(target) = state.steps.get_mut(target_idx) {
                target.id = definitive_id;
                target.status = updated.status;
                if !updated.text.trim().is_empty() {
                    target.text = updated.text;
                }
                if updated.active_text.is_some() {
                    target.active_text = updated.active_text;
                }
            }
            return Some(state.snapshot());
        }
    }
    state.steps[idx].id = definitive_id;
    Some(state.snapshot())
}

pub(super) fn extract_claude_task_id(
    tool_use_result: Option<&Value>,
    result_content: Option<&Value>,
) -> Option<String> {
    if let Some(outcome) = tool_use_result {
        if let Some(id) = value_as_id(
            outcome
                .pointer("/task/id")
                .or_else(|| outcome.get("taskId"))
                .or_else(|| outcome.get("task_id"))
                .or_else(|| outcome.get("id")),
        ) {
            return Some(id);
        }
    }
    let content = result_content?;
    if let Some(id) = value_as_id(
        content
            .pointer("/task/id")
            .or_else(|| content.get("taskId"))
            .or_else(|| content.get("task_id"))
            .or_else(|| content.get("id")),
    ) {
        return Some(id);
    }
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    if let Ok(parsed) = serde_json::from_str::<Value>(text.trim()) {
        if let Some(id) = value_as_id(
            parsed
                .pointer("/task/id")
                .or_else(|| parsed.get("taskId"))
                .or_else(|| parsed.get("task_id"))
                .or_else(|| parsed.get("id")),
        ) {
            return Some(id);
        }
    }
    extract_task_id_from_text(&text)
}

pub(super) fn extract_task_id_from_text(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for marker in ["task #", "task id:", "task_id:", "taskid:", "id:"] {
        if let Some(pos) = lower.find(marker) {
            let rest = text[pos + marker.len()..].trim_start();
            let token: String = rest
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
                .collect();
            if let Some(cleaned) = clean_id(&token) {
                return Some(cleaned);
            }
        }
    }
    None
}
