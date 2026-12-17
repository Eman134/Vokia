use serde_json::{json, Value};

use crate::i18n::{text, Locale};

use super::common::obj_schema;

pub(in crate::commands::dispatcher) fn schema_set_advisor_config(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "settings": { "type": "object" },
        }),
        &[],
    )
}

pub(in crate::commands::dispatcher) fn schema_ask_advisor(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "question": { "type": "string" },
        }),
        &[],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_routing_table(_locale: Locale) -> Value {
    obj_schema(json!({ "table": { "type": "object" } }), &["table"])
}

pub(in crate::commands::dispatcher) fn schema_set_step_model(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "agent": { "type": "string" },
            "tier": { "type": ["string", "null"], "enum": ["basic", "intermediate", "advanced", null] },
            "effort": { "type": ["string", "null"], "enum": ["low", "medium", "high", "xhigh", "max", null] },
        }),
        &["projectId", "itemId", "agent"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_economy_level(_locale: Locale) -> Value {
    obj_schema(
        json!({ "level": { "type": "string", "enum": ["normal", "economic"] } }),
        &["level"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_economy_config(_locale: Locale) -> Value {
    obj_schema(json!({ "config": { "type": "object" } }), &["config"])
}

pub(in crate::commands::dispatcher) fn schema_role_create(locale: Locale) -> Value {
    obj_schema(
        json!({ "draft": {
            "type": "object",
            "description": text(locale, "dispatcher.schemas.roleCreateDraft"),
        } }),
        &["draft"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_agent_instructions(_locale: Locale) -> Value {
    obj_schema(
        json!({ "id": { "type": "string" }, "text": { "type": "string" } }),
        &["id", "text"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_temporary_override(locale: Locale) -> Value {
    obj_schema(
        json!({
            "agent": { "type": "string" },
            "cli": { "type": "string" },
            "modelTier": { "type": "string" },
            "model": { "type": "string" },
            "reasoningEffort": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.reasoningEffort"),
            },
            "reason": { "type": "string" },
            "expiresInMs": { "type": "integer" },
        }),
        &["agent", "cli"],
    )
}

pub(in crate::commands::dispatcher) fn schema_reorder_layers(_locale: Locale) -> Value {
    obj_schema(
        json!({ "ids": { "type": "array", "items": { "type": "string" } } }),
        &["ids"],
    )
}

pub(in crate::commands::dispatcher) fn schema_save_team(_locale: Locale) -> Value {
    obj_schema(
        json!({ "draft": { "type": "object" }, "leaderAgent": { "type": "string" } }),
        &["draft"],
    )
}

pub(in crate::commands::dispatcher) fn schema_unplace_agent(_locale: Locale) -> Value {
    obj_schema(json!({ "agentId": { "type": "string" } }), &["agentId"])
}

pub(in crate::commands::dispatcher) fn schema_save_team_flow(_locale: Locale) -> Value {
    obj_schema(
        json!({ "teamId": { "type": "string" }, "draft": { "type": "object" } }),
        &["teamId", "draft"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_final_validation(_locale: Locale) -> Value {
    obj_schema(
        json!({ "teamId": { "type": "string" }, "mode": { "type": "string" } }),
        &["teamId", "mode"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_judge_full_flow(_locale: Locale) -> Value {
    obj_schema(
        json!({ "teamId": { "type": "string" }, "enabled": { "type": "boolean" } }),
        &["teamId", "enabled"],
    )
}

pub(in crate::commands::dispatcher) fn schema_save_orchestration_settings(_locale: Locale) -> Value {
    obj_schema(json!({ "settings": { "type": "object" } }), &["settings"])
}

pub(in crate::commands::dispatcher) fn schema_create_channel(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "name": { "type": "string" },
            "members": { "type": "array", "items": { "type": "string" } },
            "instructions": { "type": "string" },
        }),
        &["projectId", "name", "members"],
    )
}

pub(in crate::commands::dispatcher) fn schema_update_channel(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "integer" },
            "name": { "type": "string" },
            "members": { "type": "array", "items": { "type": "string" } },
            "instructions": { "type": "string" },
        }),
        &["projectId", "id", "name", "members"],
    )
}

pub(in crate::commands::dispatcher) fn schema_delete_channel(_locale: Locale) -> Value {
    obj_schema(
        json!({ "projectId": { "type": "integer" }, "id": { "type": "integer" } }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_ask_btw(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer", "description": text(locale, "dispatcher.schemas.optionalProjectId") },
            "agent": { "type": "string", "description": text(locale, "dispatcher.schemas.optionalTargetAgentId") },
            "itemId": { "type": "string", "description": text(locale, "dispatcher.schemas.optionalCardId") },
            "question": { "type": "string", "description": text(locale, "dispatcher.schemas.btwQuestion") },
        }),
        &["question"],
    )
}

pub(in crate::commands::dispatcher) fn schema_ack_inbox_item(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "kind": { "type": "string", "enum": ["review", "error"] },
            "reference": { "type": "string" },
            "detail": { "type": "string" },
        }),
        &["projectId", "kind", "reference"],
    )
}
