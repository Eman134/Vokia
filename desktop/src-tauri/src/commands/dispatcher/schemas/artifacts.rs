use serde_json::{json, Value};

use crate::db::ARTIFACT_KINDS;
use crate::i18n::{text, Locale};

use super::common::obj_schema;

pub(in crate::commands::dispatcher) fn schema_artifact_ref(_locale: Locale) -> Value {
    obj_schema(
        json!({ "projectId": { "type": "integer" }, "id": { "type": "string" } }),
        &["projectId", "id"],
    )
}

fn artifact_kind_names() -> Vec<&'static str> {
    ARTIFACT_KINDS.iter().map(|kind| kind.kind).collect()
}

pub(in crate::commands::dispatcher) fn schema_artifact_create(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "kind": { "type": "string", "enum": artifact_kind_names() },
            "title": { "type": "string" },
            "summary": { "type": "string" },
            "body": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.artifactBody"),
            },
            "filePath": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.artifactFilePath"),
            },
            "sourceUrl": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.artifactSourceUrl"),
            },
            "tags": { "type": "array", "items": { "type": "string" } },
            "tabs": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "title": { "type": "string" },
                        "body": { "type": "string" }
                    },
                    "required": ["id", "title", "body"]
                }
            },
            "author": { "type": "string" },
            "groupId": { "type": "string" },
        }),
        &["projectId", "kind", "title"],
    )
}

pub(in crate::commands::dispatcher) fn schema_import_artifact_link(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "url": { "type": "string" },
            "title": { "type": "string" },
            "groupId": { "type": "string" },
            "author": { "type": "string" },
        }),
        &["projectId", "url"],
    )
}

pub(in crate::commands::dispatcher) fn schema_triage_artifact(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "instructions": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.triageInstructions"),
            },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_artifact_update(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "expectedUpdatedAt": { "type": "integer" },
            "title": { "type": "string" },
            "summary": { "type": "string" },
            "body": { "type": "string" },
            "filePath": { "type": "string" },
            "tags": { "type": "array", "items": { "type": "string" } },
            "tabs": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "title": { "type": "string" },
                        "body": { "type": "string" }
                    },
                    "required": ["id", "title", "body"]
                }
            },
            "groupId": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_artifact_group_create(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "name": { "type": "string" },
            "description": { "type": "string" },
            "color": { "type": "string" },
            "sortOrder": { "type": "integer" },
        }),
        &["projectId", "name"],
    )
}

pub(in crate::commands::dispatcher) fn schema_artifact_group_update(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "name": { "type": "string" },
            "description": { "type": "string" },
            "color": { "type": "string" },
            "sortOrder": { "type": "integer" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_assign_artifacts_group(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "artifactIds": { "type": "array", "items": { "type": "string" } },
            "groupId": { "type": "string" },
        }),
        &["projectId", "artifactIds"],
    )
}

pub(in crate::commands::dispatcher) fn schema_artifact_check(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "index": { "type": "integer", "minimum": 0 },
            "done": { "type": "boolean" },
        }),
        &["projectId", "id", "index", "done"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_artifact_criterion(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "artifactId": { "type": "string" },
            "criterionId": { "type": "string" },
            "done": { "type": "boolean" },
        }),
        &["projectId", "artifactId", "criterionId", "done"],
    )
}

pub(in crate::commands::dispatcher) fn schema_save_artifact_version(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "label": { "type": "string" },
            "author": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_restore_artifact_version(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "versionId": { "type": "integer" },
        }),
        &["projectId", "id", "versionId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_read_layers(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "frameId": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_find_layers(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "frameId": { "type": "string" },
            "text": { "type": "string" },
            "name": { "type": "string" },
            "tag": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_edit_layers(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "frameId": { "type": "string" },
            "operations": { "type": "array", "items": { "type": "object" } },
            "author": { "type": "string" },
            "label": { "type": "string" },
        }),
        &["projectId", "id", "frameId", "operations"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_put_frame(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "frameId": { "type": "string" },
            "title": { "type": "string" },
            "width": { "type": "integer" },
            "height": { "type": "integer" },
            "x": { "type": "integer" },
            "y": { "type": "integer" },
            "html": { "type": "string", "description": "Full HTML/CSS/JS document for this frame (rendered in sandboxed iframe)." },
            "device": { "type": "string", "enum": ["desktop", "laptop", "tablet", "mobile", "custom"] },
            "focus": { "type": "string" },
            "author": { "type": "string" },
        }),
        &["projectId", "id", "frameId", "title"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_delete_frame(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "frameId": { "type": "string" },
        }),
        &["projectId", "id", "frameId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_patch_frame(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "frameId": { "type": "string" },
            "operations": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "op": { "type": "string", "enum": ["replace", "insert_before", "insert_after", "remove", "append"] },
                        "find": { "type": "string" },
                        "html": { "type": "string" },
                        "all": { "type": "boolean" },
                    },
                    "required": ["op"],
                },
            },
            "focus": { "type": "string" },
            "author": { "type": "string" },
        }),
        &["projectId", "id", "frameId", "operations"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_undo_turn(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "agent": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_turns(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_comment(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "action": { "type": "string", "enum": ["add", "resolve", "reopen", "delete"] },
            "frameId": { "type": "string" },
            "selector": { "type": "string" },
            "text": { "type": "string" },
            "commentId": { "type": "string" },
            "author": { "type": "string" },
        }),
        &["projectId", "id", "action"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_put_asset(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "name": { "type": "string" },
            "path": { "type": "string" },
            "dataUri": { "type": "string" },
            "remove": { "type": "boolean" },
        }),
        &["projectId", "id", "name"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_export(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "dir": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_export_zip(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "path": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_import_zip(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "path": { "type": "string" },
        }),
        &["projectId", "path"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prototype_inspect_frame(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "frameId": { "type": "string" },
            "screenshot": { "type": "boolean" },
        }),
        &["projectId", "id", "frameId"],
    )
}
