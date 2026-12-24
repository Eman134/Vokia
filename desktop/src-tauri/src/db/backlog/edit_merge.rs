use serde_json::{Map, Value};

use super::super::error::DbError;
use super::model::BacklogItem;

const ELEMENT_ID: &str = "id";

// A tela edita uma cópia que pode estar velha: sobre o card atual entra só o que ela mudou, para não desfazer o que o
// agente gravou nesse meio-tempo.
pub(super) fn merge_edit(current: &BacklogItem, base: &BacklogItem, edited: &BacklogItem) -> Result<BacklogItem, DbError> {
    let invalid = |error: serde_json::Error| DbError::BacklogItemData { item_id: current.id.clone(), reason: error.to_string() };
    let value = |item: &BacklogItem| serde_json::to_value(item).map_err(invalid);
    serde_json::from_value(merge(&value(current)?, &value(base)?, &value(edited)?)).map_err(invalid)
}

fn merge(current: &Value, base: &Value, edited: &Value) -> Value {
    if edited == base {
        return current.clone();
    }
    match (current, edited) {
        (Value::Object(current), Value::Object(edited)) => merge_object(current, base, edited),
        (Value::Array(current), Value::Array(edited)) => merge_list(current, base.as_array().map_or(&[], Vec::as_slice), edited),
        _ => edited.clone(),
    }
}

fn merge_object(current: &Map<String, Value>, base: &Value, edited: &Map<String, Value>) -> Value {
    let field = |map: &Map<String, Value>, key: &str| map.get(key).cloned().unwrap_or(Value::Null);
    let keys = current.keys().chain(edited.keys().filter(|key| !current.contains_key(*key)));
    let merged = keys
        .map(|key| (key.clone(), merge(&field(current, key), base.get(key).unwrap_or(&Value::Null), &field(edited, key))))
        .filter(|(_, value)| !value.is_null());
    Value::Object(merged.collect())
}

fn merge_list(current: &[Value], base: &[Value], edited: &[Value]) -> Value {
    let key = |value: &Value| value.get(ELEMENT_ID).unwrap_or(value).clone();
    let find = |list: &[Value], wanted: &Value| list.iter().find(|value| key(value) == *wanted).cloned();
    let mut merged: Vec<Value> = current
        .iter()
        .filter_map(|value| match (find(base, &key(value)), find(edited, &key(value))) {
            (Some(_), None) => None,
            (Some(before), Some(after)) => Some(merge(value, &before, &after)),
            _ => Some(value.clone()),
        })
        .collect();
    let added = edited.iter().filter(|value| find(base, &key(value)).is_none() && find(current, &key(value)).is_none());
    merged.extend(added.cloned());
    Value::Array(merged)
}
