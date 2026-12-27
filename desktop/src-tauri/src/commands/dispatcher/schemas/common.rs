use serde_json::{json, Value};

use crate::i18n::Locale;

pub(in crate::commands::dispatcher) fn empty_object_schema(_locale: Locale) -> Value {
    json!({ "type": "object" })
}

pub(super) fn obj_schema(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

pub(in crate::commands::dispatcher) fn schema_id(_locale: Locale) -> Value {
    obj_schema(json!({ "id": { "type": "string" } }), &["id"])
}

pub(in crate::commands::dispatcher) fn schema_provider_commands(_locale: Locale) -> Value {
    obj_schema(json!({ "id": { "type": "string" }, "projectId": { "type": "integer" } }), &["id"])
}

pub(in crate::commands::dispatcher) fn schema_draft(_locale: Locale) -> Value {
    obj_schema(json!({ "draft": { "type": "object" } }), &["draft"])
}

pub(in crate::commands::dispatcher) fn schema_agent(_locale: Locale) -> Value {
    obj_schema(json!({ "agent": { "type": "string" } }), &["agent"])
}

pub(in crate::commands::dispatcher) fn schema_project_id(_locale: Locale) -> Value {
    obj_schema(
        json!({ "projectId": { "type": "integer" } }),
        &["projectId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_backlog_item(_locale: Locale) -> Value {
    obj_schema(
        json!({ "projectId": { "type": "integer" }, "itemId": { "type": "string" } }),
        &["projectId", "itemId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_delete_backlog_item(_locale: Locale) -> Value {
    obj_schema(
        json!({ "projectId": { "type": "integer" }, "itemId": { "type": "string" }, "cascade": { "type": "boolean" } }),
        &["projectId", "itemId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_read_attachment_preview(_locale: Locale) -> Value {
    obj_schema(json!({ "projectId": { "type": "integer" }, "path": { "type": "string" } }), &["path"])
}

pub(in crate::commands::dispatcher) fn schema_id_edit(_locale: Locale) -> Value {
    obj_schema(
        json!({ "id": { "type": "string" }, "edit": { "type": "object" } }),
        &["id", "edit"],
    )
}

pub(in crate::commands::dispatcher) fn schema_id_draft(_locale: Locale) -> Value {
    obj_schema(
        json!({ "id": { "type": "string" }, "draft": { "type": "object" } }),
        &["id", "draft"],
    )
}

pub(in crate::commands::dispatcher) fn schema_optional_id(_locale: Locale) -> Value {
    obj_schema(json!({ "id": { "type": "string" } }), &[])
}

pub(in crate::commands::dispatcher) fn schema_read_tweet(_locale: Locale) -> Value {
    obj_schema(
        json!({ "url": { "type": "string", "description": "Tweet URL from x.com or twitter.com" } }),
        &["url"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_setting(_locale: Locale) -> Value {
    obj_schema(
        json!({ "key": { "type": "string" }, "value": { "type": "string" } }),
        &["key", "value"],
    )
}

pub(in crate::commands::dispatcher) fn schema_erase_all_data(_locale: Locale) -> Value {
    obj_schema(json!({ "confirm": { "type": "boolean" } }), &["confirm"])
}

pub(in crate::commands::dispatcher) fn schema_optional_project_id(_locale: Locale) -> Value {
    obj_schema(json!({ "projectId": { "type": "integer" } }), &[])
}

pub(in crate::commands::dispatcher) fn schema_integer_id(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "integer" },
        }),
        &["id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_execution_origin(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": ["string", "null"] },
            "channelId": { "type": ["integer", "null"] },
            "roomId": { "type": ["string", "null"] },
        }),
        &["projectId"],
    )
}
