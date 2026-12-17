use serde_json::{json, Value};

use crate::db::ArtifactDocument;

const CARD_EXCERPT_MAX_CHARS: usize = 200;

fn compact_excerpt(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed.chars().take(CARD_EXCERPT_MAX_CHARS).collect()
}

pub(crate) fn entity_card_marker(payload: Value) -> String {
    let safe = payload.to_string().replace("-->", "--\\u003e");
    format!("<!-- vokia:card:{safe} -->")
}

pub(crate) fn artifact_entity_card(document: &ArtifactDocument) -> String {
    let value = serde_json::to_value(document).unwrap_or(Value::Null);
    artifact_entity_card_from_json(&value).unwrap_or_default()
}

// Aceita o documento já serializado (camelCase), como volta dos comandos do dispatcher.
pub(crate) fn artifact_entity_card_from_json(document: &Value) -> Option<String> {
    let text = |field: &str| document.get(field).and_then(Value::as_str);
    let tab_count = document.get("tabs").and_then(Value::as_array).map_or(0, Vec::len);
    Some(entity_card_marker(json!({
        "type": "artifact",
        "id": text("id")?,
        "kind": text("kind"),
        "title": text("title")?,
        "subtitle": text("summary"),
        "excerpt": compact_excerpt(text("body").unwrap_or_default()),
        "filePath": text("filePath"),
        "tabCount": tab_count,
        "saved": true,
    })))
}

pub(crate) fn plan_entity_card(item_id: &str, state: &str, proposal: &str) -> String {
    let mut meta = Vec::new();
    if !state.trim().is_empty() {
        meta.push(state.trim().to_string());
    }
    entity_card_marker(json!({
        "type": "plan",
        "id": format!("plano-{item_id}"),
        "targetId": item_id,
        "title": format!("Plano · {item_id}"),
        "subtitle": compact_excerpt(proposal),
        "meta": meta,
        "saved": true,
    }))
}

pub(crate) fn backlog_entity_card(id: &str, title: &str, column: &str) -> String {
    entity_card_marker(json!({
        "type": "backlog",
        "id": id,
        "targetId": id,
        "title": title,
        "meta": [id, column],
        "saved": true,
    }))
}
