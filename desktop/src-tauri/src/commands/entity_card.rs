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
    entity_card_marker(json!({
        "type": "artifact",
        "id": document.id,
        "kind": document.kind,
        "title": document.title,
        "subtitle": document.summary,
        "excerpt": compact_excerpt(&document.body),
        "filePath": document.file_path,
        "tabCount": document.tabs.len(),
        "saved": true,
    }))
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
