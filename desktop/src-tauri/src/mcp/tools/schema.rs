use std::sync::OnceLock;

use super::definitions::definitions;
use crate::i18n::{format, text, Locale};
use serde::Deserialize;
use serde_json::json;
use serde_json::Value;

// Campos desconhecidos (inclusive project_id e agent) são ignorados: o projeto e o agente vêm só do Binding.
pub(in crate::mcp) fn parse<T: for<'de> Deserialize<'de>>(
    locale: Locale,
    tool: &str,
    arguments: &Value,
) -> Result<T, String> {
    let normalized = if arguments.is_null() {
        json!({})
    } else {
        arguments.clone()
    };
    serde_json::from_value(normalized.clone()).map_err(|error| {
        let error_text = error.to_string();
        let hint = describe_parse_issue(locale, tool, &normalized, &error_text).unwrap_or_default();
        let key = if hint.is_empty() {
            "mcpResults.invalidArguments"
        } else {
            "mcpResults.invalidArgumentsHint"
        };
        format(
            locale,
            key,
            &[("tool", tool), ("error", &error_text), ("hint", &hint)],
        )
    })
}

pub(super) fn describe_parse_issue(
    locale: Locale,
    tool: &str,
    arguments: &Value,
    error_text: &str,
) -> Option<String> {
    if error_text.starts_with("missing field `") {
        return None;
    }
    static CACHED_DEFINITIONS: OnceLock<Vec<Value>> = OnceLock::new();
    let defs = CACHED_DEFINITIONS.get_or_init(|| definitions(Locale::default()));
    let schema = defs
        .iter()
        .find(|def| def["name"].as_str() == Some(tool))?;
    let properties = schema["inputSchema"]["properties"].as_object()?;
    let Some(obj) = arguments.as_object() else {
        let required: Vec<&str> = schema["inputSchema"]["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let required_text = if required.is_empty() {
            text(locale, "mcpResults.none").to_string()
        } else {
            required.join(", ")
        };
        return Some(format(
            locale,
            "mcpResults.hintExpectedObject",
            &[("required", &required_text)],
        ));
    };
    let mut issues = Vec::new();
    for (key, value) in obj {
        let Some(prop) = properties.get(key) else {
            continue;
        };
        if !matches_schema_type(value, &prop["type"]) {
            issues.push(format(
                locale,
                "mcpResults.hintFieldType",
                &[
                    ("key", key),
                    ("got", value_kind(value)),
                    ("expected", &schema_type_label(locale, &prop["type"])),
                ],
            ));
        }
    }
    if issues.is_empty() {
        None
    } else {
        Some(issues.join("; "))
    }
}

pub(super) fn value_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

pub(super) fn schema_type_label(locale: Locale, schema_type: &Value) -> String {
    match schema_type {
        Value::String(s) => s.clone(),
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" | "),
        _ => text(locale, "mcpResults.anyValidValue").to_string(),
    }
}

pub(super) fn matches_schema_type(value: &Value, schema_type: &Value) -> bool {
    if value.is_null() {
        return true;
    }
    match schema_type {
        Value::String(expected) => matches_single_type(value, expected),
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_str)
            .any(|expected| matches_single_type(value, expected)),
        _ => true,
    }
}

pub(super) fn matches_single_type(value: &Value, expected: &str) -> bool {
    match expected {
        "string" => value.is_string(),
        "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "null" => value.is_null(),
        _ => true,
    }
}
