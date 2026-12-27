use serde_json::{json, Value};

use crate::db::ArtifactDocument;

const CARD_EXCERPT_MAX_CHARS: usize = 200;
const MEMORY_TITLE_MAX_CHARS: usize = 80;

fn compact_text(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut chars = trimmed.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

fn compact_excerpt(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed.chars().take(CARD_EXCERPT_MAX_CHARS).collect()
}

fn text_field<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value
        .get(field)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn id_string(value: &Value, field: &str) -> Option<String> {
    let raw = value.get(field)?;
    if let Some(text) = raw.as_str() {
        let trimmed = text.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    raw.as_i64().map(|n| n.to_string())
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

pub(crate) fn backlog_entity_card_from_json(item: &Value) -> Option<String> {
    if let Some(outcome) = text_field(item, "outcome") {
        if outcome != "criado" {
            return None;
        }
    }
    let id = text_field(item, "id")?;
    let title = text_field(item, "title")?;
    let display_id = text_field(item, "publicId").unwrap_or(id);
    let column = text_field(item, "column")
        .or_else(|| text_field(item, "state"))
        .unwrap_or_default();
    let mut meta = vec![display_id.to_string()];
    if !column.is_empty() {
        meta.push(column.to_string());
    }
    Some(entity_card_marker(json!({
        "type": "backlog",
        "id": id,
        "targetId": id,
        "title": title,
        "meta": meta,
        "saved": true,
    })))
}

pub(crate) fn artifact_group_entity_card_from_json(group: &Value) -> Option<String> {
    let id = text_field(group, "id")?;
    let title = text_field(group, "name")?;
    Some(entity_card_marker(json!({
        "type": "artifact_group",
        "id": id,
        "targetId": id,
        "title": title,
        "subtitle": text_field(group, "description"),
        "saved": true,
    })))
}

pub(crate) fn milestone_entity_card_from_json(sprint: &Value) -> Option<String> {
    let id = text_field(sprint, "id")?;
    let title = text_field(sprint, "name")?;
    Some(entity_card_marker(json!({
        "type": "milestone",
        "id": id,
        "targetId": id,
        "title": title,
        "subtitle": text_field(sprint, "goal"),
        "saved": true,
    })))
}

pub(crate) fn agent_entity_card_from_json(profile: &Value) -> Option<String> {
    let id = text_field(profile, "id")?;
    let title = text_field(profile, "name")?;
    Some(entity_card_marker(json!({
        "type": "agent",
        "id": id,
        "targetId": id,
        "title": title,
        "subtitle": text_field(profile, "role"),
        "saved": true,
    })))
}

pub(crate) fn role_entity_card_from_json(role: &Value) -> Option<String> {
    let id = text_field(role, "id")?;
    let title = text_field(role, "name")?;
    Some(entity_card_marker(json!({
        "type": "role",
        "id": id,
        "targetId": title,
        "title": title,
        "subtitle": text_field(role, "description"),
        "saved": true,
    })))
}

pub(crate) fn channel_entity_card_from_json(channel: &Value) -> Option<String> {
    let id = id_string(channel, "id")?;
    let name = text_field(channel, "name")?;
    Some(entity_card_marker(json!({
        "type": "channel",
        "id": id,
        "targetId": name,
        "title": name,
        "saved": true,
    })))
}

pub(crate) fn project_entity_card_from_json(project: &Value) -> Option<String> {
    let id = id_string(project, "id")?;
    let title = text_field(project, "name")?;
    Some(entity_card_marker(json!({
        "type": "project",
        "id": id,
        "targetId": id,
        "title": title,
        "saved": true,
    })))
}

pub(crate) fn memory_entity_card_from_json(memory: &Value) -> Option<String> {
    let id = text_field(memory, "id")?;
    let fact = text_field(memory, "fact")?;
    let title = compact_text(fact, MEMORY_TITLE_MAX_CHARS);
    Some(entity_card_marker(json!({
        "type": "memory",
        "id": id,
        "targetId": id,
        "title": title,
        "saved": true,
    })))
}

fn plan_entity_card_from_request(requested: &Value) -> Option<String> {
    let item_id = text_field(requested, "itemId").or_else(|| text_field(requested, "item_id"))?;
    let plan = requested.get("plan");
    let state = plan.and_then(|value| text_field(value, "state")).unwrap_or_default();
    let proposal = plan.and_then(|value| text_field(value, "proposal")).unwrap_or_default();
    Some(plan_entity_card(item_id, state, proposal))
}

// Gera o marcador de redirecionamento na conversa para comandos de criação executados por agentes.
pub(crate) fn entity_card_for_command(
    command: &str,
    requested: &Value,
    outcome: &Value,
) -> Option<String> {
    match command {
        "create_artifact" | "duplicate_artifact" | "import_artifact_link" => {
            artifact_entity_card_from_json(outcome)
        }
        "create_artifact_group" => artifact_group_entity_card_from_json(outcome),
        "create_backlog_item"
        | "duplicate_backlog_item"
        | "create_request_from_proposal"
        | "import_plan" => backlog_entity_card_from_json(outcome),
        "save_item_plan" => plan_entity_card_from_request(requested),
        "create_sprint" => milestone_entity_card_from_json(outcome),
        "create_agent" => agent_entity_card_from_json(outcome),
        "role_create" => role_entity_card_from_json(outcome),
        "create_channel" => channel_entity_card_from_json(outcome),
        "create_project" => project_entity_card_from_json(outcome),
        "save_project_memory" | "memory_graph_save" => memory_entity_card_from_json(outcome),
        _ => None,
    }
}
