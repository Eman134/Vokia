use serde_json::{json, Value};

use crate::i18n::{text, Locale};

use super::common::obj_schema;

pub(in crate::commands::dispatcher) fn schema_steer_ephemeral_turn(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "roomId": { "type": "string" },
            "text": { "type": "string" },
        }),
        &["roomId", "text"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_ephemeral_room_error(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "roomId": { "type": "string" },
            "message": { "type": "string" },
        }),
        &["roomId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_list_agents(_locale: Locale) -> Value {
    obj_schema(json!({ "agent": { "type": "string" } }), &[])
}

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

pub(in crate::commands::dispatcher) fn schema_post_call_recap(_locale: Locale) -> Value {
    let request = obj_schema(
        json!({
            "text": { "type": "string" },
            "sentAt": { "type": "integer" },
            "status": { "type": "string", "enum": ["done", "waiting", "running", "failed"] },
            "outcome": { "type": "string" },
        }),
        &["text", "sentAt", "status"],
    );
    let recap = obj_schema(
        json!({
            "startedAt": { "type": "integer" },
            "endedAt": { "type": "integer" },
            "documentId": { "type": "string" },
            "documentTitle": { "type": "string" },
            "requests": { "type": "array", "items": request },
        }),
        &["startedAt", "endedAt", "requests"],
    );
    obj_schema(
        json!({
            "agent": { "type": "string" },
            "projectId": { "type": "integer" },
            "channelId": { "type": "integer" },
            "itemId": { "type": "string" },
            "roomId": { "type": "string" },
            "recap": recap,
        }),
        &["agent", "recap"],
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

pub(in crate::commands::dispatcher) fn schema_send_request(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "to": { "type": "string" },
            "text": { "type": "string" },
            "runId": { "type": ["integer", "null"] },
            "itemId": { "type": ["string", "null"] },
            "channelId": { "type": ["integer", "null"] },
            "attachments": { "type": ["array", "null"], "items": { "type": "string" } },
            "steer": { "type": "boolean" },
            "userAuthored": { "type": "boolean" },
            "worktreePath": { "type": ["string", "null"] },
        }),
        &["projectId", "to", "text"],
    )
}

pub(in crate::commands::dispatcher) fn schema_enqueue_queued_request(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "to": { "type": "string" },
            "text": { "type": "string" },
            "channelId": { "type": ["integer", "null"] },
            "itemId": { "type": ["string", "null"] },
            "attachments": { "type": ["array", "null"], "items": { "type": "string" } },
            "userAuthored": { "type": "boolean" },
            "worktreePath": { "type": ["string", "null"] },
        }),
        &["projectId", "to", "text"],
    )
}

pub(in crate::commands::dispatcher) fn schema_update_queued_request(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "integer" },
            "text": { "type": "string" },
            "attachments": { "type": ["array", "null"], "items": { "type": "string" } },
        }),
        &["id", "text"],
    )
}

pub(in crate::commands::dispatcher) fn schema_move_queued_request(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "integer" },
            "direction": { "type": "string" },
            "scope": { "type": ["string", "null"], "enum": ["project", "conversation", null] },
        }),
        &["id", "direction"],
    )
}

pub(in crate::commands::dispatcher) fn schema_remove_queued_request(_locale: Locale) -> Value {
    obj_schema(json!({ "id": { "type": "integer" } }), &["id"])
}

pub(in crate::commands::dispatcher) fn schema_answer_permission(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string" },
            "allow": { "type": "boolean" },
            "always": { "type": "boolean" },
            "root": { "type": "boolean" },
            "reason": { "type": ["string", "null"] },
        }),
        &["id", "allow", "always"],
    )
}

pub(in crate::commands::dispatcher) fn schema_answer_decision(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "integer" },
            "answer": { "type": "string" },
        }),
        &["id", "answer"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_agent_paused(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "agent": { "type": "string" },
            "paused": { "type": "boolean" },
        }),
        &["projectId", "agent", "paused"],
    )
}

pub(in crate::commands::dispatcher) fn schema_assign_agent_section(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "agent": { "type": "string" },
            "section": { "type": ["string", "null"] },
            "createIfMissing": { "type": "boolean" },
        }),
        &["agent"],
    )
}

pub(in crate::commands::dispatcher) fn schema_save_project_memory(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "fact": { "type": "string" },
            "source": { "type": ["string", "null"] },
            "category": { "type": ["string", "null"] },
        }),
        &["projectId", "fact"],
    )
}

pub(in crate::commands::dispatcher) fn schema_memory_graph_query(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "query": { "type": "string" },
            "limit": { "type": ["integer", "null"] },
            "compact": { "type": "boolean" },
            "intent": { "type": "string" },
        }),
        &["projectId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_memory_graph_save(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "fact": { "type": "string" },
            "category": { "type": ["string", "null"] },
            "files": { "type": "array", "items": { "type": "string" } },
            "cardId": { "type": ["string", "null"] },
            "author": { "type": ["string", "null"] },
            "wing": { "type": ["string", "null"] },
            "room": { "type": ["string", "null"] },
            "supersedeId": { "type": ["integer", "null"] },
            "keywords": { "type": "array", "items": { "type": "string" } },
            "relations": { "type": "array", "items": { "type": "object" } },
        }),
        &["projectId", "fact"],
    )
}

pub(in crate::commands::dispatcher) fn schema_request_target(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "to": { "type": "string" },
            "itemId": { "type": ["string", "null"] },
            "channelId": { "type": ["integer", "null"] },
        }),
        &["projectId", "to"],
    )
}

pub(in crate::commands::dispatcher) fn schema_agent_console(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "agent": { "type": "string" },
        }),
        &["projectId", "agent"],
    )
}

pub(in crate::commands::dispatcher) fn schema_save_agent_sections(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "sections": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": { "id": { "type": "string" }, "name": { "type": "string" }, "collapsed": { "type": "boolean" } },
                    "required": ["id", "name", "collapsed"],
                },
            },
            "assignments": { "type": "object" },
            "uncategorizedCollapsed": { "type": "boolean" },
            "defaultSeeded": { "type": "boolean" },
        }),
        &["sections", "assignments"],
    )
}
