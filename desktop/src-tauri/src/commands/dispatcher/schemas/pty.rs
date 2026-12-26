use serde_json::{json, Value};

use crate::i18n::Locale;

use super::common::obj_schema;

pub(in crate::commands::dispatcher) fn schema_pty_spawn(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "providerId": { "type": "string" },
            "model": { "type": ["string", "null"] },
            "effort": { "type": ["string", "null"] },
            "cwd": { "type": ["string", "null"] },
            "command": { "type": ["string", "null"] },
            "cols": { "type": ["integer", "null"] },
            "rows": { "type": ["integer", "null"] },
            "title": { "type": ["string", "null"] },
        }),
        &["providerId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_pty_list(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "includeReplay": { "type": "boolean" },
        }),
        &[],
    )
}

pub(in crate::commands::dispatcher) fn schema_pty_resume(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string" },
            "force": { "type": "boolean" },
        }),
        &["id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_pty_workspace_state(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "workspaceOpen": { "type": ["boolean", "null"] },
            "dockMode": { "type": ["boolean", "null"] },
            "layoutMode": { "type": ["string", "null"] },
            "focusedId": { "type": ["string", "null"] },
            "zoomedId": { "type": ["string", "null"] },
        }),
        &[],
    )
}

pub(in crate::commands::dispatcher) fn schema_pty_title(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string" },
            "title": { "type": "string" },
        }),
        &["id", "title"],
    )
}

pub(in crate::commands::dispatcher) fn schema_pty_write(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string" },
            "data": { "type": "string" },
        }),
        &["id", "data"],
    )
}

pub(in crate::commands::dispatcher) fn schema_pty_resize(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string" },
            "cols": { "type": "integer" },
            "rows": { "type": "integer" },
        }),
        &["id", "cols", "rows"],
    )
}

pub(in crate::commands::dispatcher) fn schema_pty_keep_awake(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string" },
            "keepAwake": { "type": "boolean" },
        }),
        &["id", "keepAwake"],
    )
}

pub(in crate::commands::dispatcher) fn schema_pty_reorder(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "orderedIds": {
                "type": "array",
                "items": { "type": "string" },
            },
        }),
        &["orderedIds"],
    )
}
