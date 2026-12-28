use super::super::super::registry::Binding;
use super::super::ToolText;
use super::super::EMPTY_VALUE;
use super::super::INVALID_OP;
use super::super::NON_INTEGER_VALUE;
use super::super::NO_VARIABLES_IN_EXCHANGE;
use super::super::OP_APPEND;
use super::super::OP_SET;
use super::super::UNSUPPORTED_VALUE;
use super::super::VARIABLES_FAILURE;
use super::args::SetVariableArgs;
use crate::agents::AgentRegistry;
use crate::i18n::{self, Locale};
use crate::orchestrator::variables_listing;
use crate::orchestrator::with_cache;
use crate::state::AppState;
use crate::task::Change;
use crate::task::VarValue;
use serde_json::Value;
use tauri::AppHandle;
use tauri::Manager;

pub(in crate::mcp::tools) fn get_variables(app: &AppHandle, binding: &Binding) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<AppState>();
    with_cache(&state, binding.project_id, |cache| {
        Ok(variables_listing(cache, &binding.agent))
    })
    .map_err(|_| VARIABLES_FAILURE.get(locale).to_string())
}

pub(in crate::mcp::tools) fn set_variable(
    app: &AppHandle,
    binding: &Binding,
    args: SetVariableArgs,
) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    if !binding.slot.lock().variables_enabled {
        return Err(NO_VARIABLES_IN_EXCHANGE.get(locale).to_string());
    }
    let name = args.name.trim().to_string();
    let changes = variable_changes(locale, &name, &args)?;
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|_| VARIABLES_FAILURE.get(locale).to_string())?;
    let state = app.state::<AppState>();
    let applied = with_cache(&state, binding.project_id, |cache| {
        Ok(cache.apply_changes(&binding.agent, changes, &team))
    })
    .map_err(|_| VARIABLES_FAILURE.get(locale).to_string())?;
    if !applied.rejected.is_empty() {
        return Err(i18n::format(
            locale,
            "mcpResults.variableRejected",
            &[("reasons", &applied.rejected.join("; "))],
        ));
    }
    let mut slot = binding.slot.lock();
    slot.variables.created_variable |= applied.created_variable;
    slot.variables.changed_value |= applied.changed_value;
    slot.variables.accepted.extend(applied.accepted);
    Ok(i18n::format(locale, "mcpResults.variableSaved", &[("name", &name)]))
}

pub(super) fn variable_changes(
    locale: Locale,
    name: &str,
    args: &SetVariableArgs,
) -> Result<Vec<Change>, String> {
    let share = args.share.unwrap_or(true);
    match args.op.as_str() {
        OP_SET => Ok(vec![Change::Set {
            name: name.to_string(),
            value: variable_value(locale, &args.value)?,
            share,
        }]),
        OP_APPEND => Ok(vec![Change::Append {
            name: name.to_string(),
            item: item_text(locale, &args.value)?,
            share,
        }]),
        _ => Err(INVALID_OP.get(locale).to_string()),
    }
}

// Texto numérico vira número, como na linha `$nome = valor`.
pub(super) fn variable_value(locale: Locale, value: &Value) -> Result<VarValue, String> {
    match value {
        Value::Number(number) => number
            .as_i64()
            .map(VarValue::Number)
            .ok_or_else(|| NON_INTEGER_VALUE.get(locale).to_string()),
        Value::String(text) if !text.trim().is_empty() => Ok(VarValue::from_text(text.trim())),
        Value::String(_) => Err(EMPTY_VALUE.get(locale).to_string()),
        _ => Err(UNSUPPORTED_VALUE.get(locale).to_string()),
    }
}

pub(super) fn item_text(locale: Locale, value: &Value) -> Result<String, String> {
    match value {
        Value::Number(number) => Ok(number.to_string()),
        Value::String(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        Value::String(_) => Err(EMPTY_VALUE.get(locale).to_string()),
        _ => Err(UNSUPPORTED_VALUE.get(locale).to_string()),
    }
}
