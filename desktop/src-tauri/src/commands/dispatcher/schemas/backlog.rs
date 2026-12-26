use serde_json::{json, Value};

use crate::i18n::{text, Locale};
use crate::plan_proposal::plan_protocol_hint;

use super::common::obj_schema;

pub(in crate::commands::dispatcher) fn schema_create_backlog_item(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "request": {
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "description": { "type": "string" },
                    "origin": { "type": "string", "enum": ["usuario", "conversa"] },
                    "links": { "type": "array", "items": { "type": "object" } },
                },
                "required": ["title", "origin"],
            },
            "workspace": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["auto", "worktree", "local"] },
                    "baseRef": { "type": "string" },
                    "branch": { "type": "string" },
                    "useExistingBranch": { "type": "boolean" },
                    "pullRequest": { "type": "integer" },
                    "copyFrom": {
                        "type": "object",
                        "properties": {
                            "itemId": { "type": "string" },
                            "includeChanges": { "type": "boolean" },
                        },
                    },
                },
            },
        }),
        &["projectId", "request"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_item_workspace_mode(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "mode": { "type": "string", "enum": ["auto", "worktree", "local"] },
        }),
        &["projectId", "itemId", "mode"],
    )
}

pub(in crate::commands::dispatcher) fn schema_save_item_plan(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "plan": {
                "type": "object",
                "properties": {
                    "state": {
                        "type": "string",
                        "description": text(locale, "dispatcher.schemas.planState"),
                    },
                    "publicId": {
                        "type": "string",
                        "description": text(locale, "dispatcher.schemas.planPublicId"),
                    },
                    "proposal": { "type": "string", "description": plan_protocol_hint(locale) },
                    "plan": {
                        "type": "object",
                        "properties": {
                            "id": { "type": "string" },
                            "name": { "type": "string" },
                            "meta": { "type": "string" },
                        },
                    },
                    "agent": { "type": "string" },
                },
                "required": ["state"],
            },
        }),
        &["projectId", "itemId", "plan"],
    )
}

pub(in crate::commands::dispatcher) fn schema_update_item_plan(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "proposal": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.updatePlanProposal"),
            },
            "expectedUpdatedAt": { "type": "integer" },
        }),
        &["projectId", "itemId", "proposal"],
    )
}

pub(in crate::commands::dispatcher) fn schema_import_plan(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "title": { "type": "string" },
            "proposal": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.importPlanProposal"),
            },
            "author": { "type": "string" },
        }),
        &["projectId", "title", "proposal"],
    )
}

pub(in crate::commands::dispatcher) fn schema_get_turn_plan(locale: Locale) -> Value {
    obj_schema(
        json!({
            "agent": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.turnPlanAgent"),
            },
            "projectId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.turnPlanProjectId"),
            },
            "cardId": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.optionalCardId"),
            },
        }),
        &["agent"],
    )
}

pub(in crate::commands::dispatcher) fn schema_stop_agent_turn(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer", "description": text(locale, "dispatcher.schemas.projectId") },
            "agent": { "type": "string", "description": text(locale, "dispatcher.schemas.activeTurnAgentId") },
            "itemId": { "type": "string", "description": text(locale, "dispatcher.schemas.optionalTurnCardId") },
        }),
        &["projectId", "agent"],
    )
}

pub(in crate::commands::dispatcher) fn schema_dismiss_decision(locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "integer", "description": text(locale, "dispatcher.schemas.dismissDecisionId") },
        }),
        &["id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_task_card(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "executionId": { "type": "integer" },
        }),
        &["projectId", "itemId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_task_run(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
        }),
        &["projectId", "itemId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_stage_review_gate(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "stageId": { "type": "string" },
            "enabled": { "type": "boolean" },
        }),
        &["projectId", "stageId", "enabled"],
    )
}

pub(in crate::commands::dispatcher) fn schema_move_backlog_item(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "column": { "type": "string" },
        }),
        &["projectId", "id", "column"],
    )
}

pub(in crate::commands::dispatcher) fn schema_reorder_backlog_column(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "column": { "type": "string" },
            "itemIds": { "type": "array", "items": { "type": "string" } },
        }),
        &["projectId", "column", "itemIds"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_item_priority(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "priority": { "type": "string" },
        }),
        &["projectId", "itemId", "priority"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_item_effort(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "effort": { "type": ["integer", "null"] },
        }),
        &["projectId", "itemId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_item_execution_style(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "executionStyle": { "type": ["string", "null"] },
        }),
        &["projectId", "itemId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_backlog_label(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "label": { "type": "string" },
        }),
        &["projectId", "itemId", "label"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_backlog_responsible(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "agent": { "type": "string" },
        }),
        &["projectId", "itemId", "agent"],
    )
}

pub(in crate::commands::dispatcher) fn schema_return_task(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "motive": { "type": "string" },
        }),
        &["projectId", "itemId", "motive"],
    )
}

pub(in crate::commands::dispatcher) fn schema_create_request_from_proposal(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "agent": { "type": "string" },
            "title": { "type": "string" },
            "detail": { "type": ["string", "null"] },
        }),
        &["projectId", "agent", "title"],
    )
}

pub(in crate::commands::dispatcher) fn schema_create_turn_checkpoint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "cardId": { "type": "string" },
            "turn": { "type": "integer" },
            "label": { "type": "string" },
        }),
        &["projectId", "cardId", "turn"],
    )
}

pub(in crate::commands::dispatcher) fn schema_checkpoint_ref(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "refName": { "type": "string" },
            "cardId": { "type": ["string", "null"] },
        }),
        &["projectId", "refName"],
    )
}

pub(in crate::commands::dispatcher) fn schema_diff_turn_checkpoints(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "fromRef": { "type": "string" },
            "toRef": { "type": ["string", "null"] },
            "cardId": { "type": ["string", "null"] },
        }),
        &["projectId", "fromRef"],
    )
}

pub(in crate::commands::dispatcher) fn schema_return_card_with_comments(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "comments": { "type": "array", "items": { "type": "object" } },
            "summary": { "type": ["string", "null"] },
        }),
        &["projectId", "itemId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_save_backlog_item(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "item": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "title": { "type": "string" },
                    "type": { "type": "string" },
                    "state": { "type": "string" },
                    "who": { "type": "string" },
                    "by": { "type": "string" },
                },
                "required": ["id", "title", "type", "state", "who", "by"],
            },
            "onlyExisting": { "type": "boolean" },
        }),
        &["projectId", "item"],
    )
}
