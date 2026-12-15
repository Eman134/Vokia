use serde_json::{json, Value};

use crate::db::ARTIFACT_KINDS;
use crate::i18n::{text, Locale};
use crate::plan_proposal::plan_protocol_hint;

pub(super) fn empty_object_schema(_locale: Locale) -> Value {
    json!({ "type": "object" })
}

pub(super) fn obj_schema(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

pub(super) fn schema_id(_locale: Locale) -> Value {
    obj_schema(json!({ "id": { "type": "string" } }), &["id"])
}

pub(super) fn schema_draft(_locale: Locale) -> Value {
    obj_schema(json!({ "draft": { "type": "object" } }), &["draft"])
}

pub(super) fn schema_create_project(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "input": {
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "symbol": { "type": "string", "description": "folder | rocket | code | shield | package | bug | wrench | sparkles | compass | key | box" },
                    "description": { "type": "string" },
                    "color": { "type": "string" },
                    "origin": {
                        "type": "object",
                        "properties": {
                            "kind": { "type": "string", "enum": ["folder", "github"] },
                            "path": { "type": "string" },
                            "repo": { "type": "string" },
                            "mode": { "type": "string", "enum": ["link", "clone"] }
                        },
                        "required": ["kind"]
                    }
                },
                "required": ["name", "symbol", "description", "origin"]
            }
        }),
        &["input"],
    )
}

pub(super) fn schema_agent(_locale: Locale) -> Value {
    obj_schema(json!({ "agent": { "type": "string" } }), &["agent"])
}

pub(super) fn schema_set_advisor_config(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "settings": { "type": "object" },
        }),
        &[],
    )
}

pub(super) fn schema_ask_advisor(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "question": { "type": "string" },
        }),
        &[],
    )
}

pub(super) fn schema_set_routing_table(_locale: Locale) -> Value {
    obj_schema(json!({ "table": { "type": "object" } }), &["table"])
}

pub(super) fn schema_set_step_model(_locale: Locale) -> Value {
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

pub(super) fn schema_set_economy_level(_locale: Locale) -> Value {
    obj_schema(
        json!({ "level": { "type": "string", "enum": ["normal", "economic"] } }),
        &["level"],
    )
}

pub(super) fn schema_set_economy_config(_locale: Locale) -> Value {
    obj_schema(json!({ "config": { "type": "object" } }), &["config"])
}

pub(super) fn schema_project_id(_locale: Locale) -> Value {
    obj_schema(
        json!({ "projectId": { "type": "integer" } }),
        &["projectId"],
    )
}

pub(super) fn schema_create_sprint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "name": { "type": "string" },
            "goal": { "type": "string" },
            "startsAt": { "type": ["integer", "null"] },
            "endsAt": { "type": ["integer", "null"] },
            "status": { "type": "string", "enum": ["planejada", "ativa", "encerrada"] },
        }),
        &["projectId", "name"],
    )
}

pub(super) fn schema_update_sprint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "name": { "type": "string" },
            "goal": { "type": "string" },
            "startsAt": { "type": ["integer", "null"] },
            "endsAt": { "type": ["integer", "null"] },
            "status": { "type": "string", "enum": ["planejada", "ativa", "encerrada"] },
        }),
        &["projectId", "id"],
    )
}

pub(super) fn schema_close_sprint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "movePendingToSprintId": { "type": ["string", "null"] },
        }),
        &["projectId", "id"],
    )
}

pub(super) fn schema_delete_sprint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(super) fn schema_set_item_sprint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "sprintId": { "type": ["string", "null"] },
        }),
        &["projectId", "itemId"],
    )
}

pub(super) fn schema_link_git_ref(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "kind": { "type": "string", "enum": ["commit", "branch", "pr", "issue"] },
            "refId": { "type": "string" },
            "label": { "type": "string" },
            "url": { "type": "string" },
        }),
        &["projectId", "itemId", "kind", "refId"],
    )
}

pub(super) fn schema_unlink_git_ref(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "linkId": { "type": "string" },
        }),
        &["projectId", "itemId", "linkId"],
    )
}

pub(super) fn schema_create_backlog_item(_locale: Locale) -> Value {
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

pub(super) fn schema_list_github_items(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "kind": { "type": "string", "enum": ["issue", "pr"] },
            "search": { "type": "string" },
            "limit": { "type": "integer" },
        }),
        &["projectId", "kind"],
    )
}

pub(super) fn schema_fetch_github_item(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "reference": { "type": "string" },
        }),
        &["projectId", "reference"],
    )
}

pub(super) fn schema_set_item_workspace_mode(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "mode": { "type": "string", "enum": ["auto", "worktree", "local"] },
        }),
        &["projectId", "itemId", "mode"],
    )
}

pub(super) fn schema_list_git_refs(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "limit": { "type": "integer" },
        }),
        &["projectId"],
    )
}

pub(super) fn schema_read_attachment_preview(_locale: Locale) -> Value {
    obj_schema(json!({ "path": { "type": "string" } }), &["path"])
}

pub(super) fn schema_role_create(locale: Locale) -> Value {
    obj_schema(
        json!({ "draft": {
            "type": "object",
            "description": text(locale, "dispatcher.schemas.roleCreateDraft"),
        } }),
        &["draft"],
    )
}

pub(super) fn schema_id_edit(_locale: Locale) -> Value {
    obj_schema(
        json!({ "id": { "type": "string" }, "edit": { "type": "object" } }),
        &["id", "edit"],
    )
}

pub(super) fn schema_id_draft(_locale: Locale) -> Value {
    obj_schema(
        json!({ "id": { "type": "string" }, "draft": { "type": "object" } }),
        &["id", "draft"],
    )
}

pub(super) fn schema_set_agent_instructions(_locale: Locale) -> Value {
    obj_schema(
        json!({ "id": { "type": "string" }, "text": { "type": "string" } }),
        &["id", "text"],
    )
}

pub(super) fn schema_set_temporary_override(locale: Locale) -> Value {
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

pub(super) fn schema_update_builtin_llm(locale: Locale) -> Value {
    obj_schema(
        json!({
            "agent": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.builtinAgent"),
            },
            "cli": { "type": "string" },
            "modelTier": { "type": "string" },
            "model": { "type": "string" },
            "reasoningEffort": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.reasoningEffort"),
            },
            "fallback": { "type": "array" },
            "followDefaultLlm": {
                "type": "boolean",
                "description": text(locale, "dispatcher.schemas.followDefaultLlm"),
            },
        }),
        &["agent"],
    )
}

pub(super) fn schema_optional_id(_locale: Locale) -> Value {
    obj_schema(json!({ "id": { "type": "string" } }), &[])
}

pub(super) fn schema_set_active_llm(locale: Locale) -> Value {
    obj_schema(
        json!({
            "cli": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.providerIdRequired"),
            },
            "modelTier": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.modelTierOptional"),
            },
            "model": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.modelIdOptional"),
            },
            "reasoningEffort": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.reasoningEffort"),
            },
        }),
        &["cli"],
    )
}

pub(super) fn schema_set_provider_enabled(locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string", "description": text(locale, "dispatcher.schemas.providerId") },
            "enabled": {
                "type": "boolean",
                "description": text(locale, "dispatcher.schemas.providerEnabled"),
            },
            "reason": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.providerDisabledReason"),
            },
        }),
        &["id", "enabled"],
    )
}

pub(super) fn schema_reorder_layers(_locale: Locale) -> Value {
    obj_schema(
        json!({ "ids": { "type": "array", "items": { "type": "string" } } }),
        &["ids"],
    )
}

pub(super) fn schema_save_team(_locale: Locale) -> Value {
    obj_schema(
        json!({ "draft": { "type": "object" }, "leaderAgent": { "type": "string" } }),
        &["draft"],
    )
}

pub(super) fn schema_unplace_agent(_locale: Locale) -> Value {
    obj_schema(json!({ "agentId": { "type": "string" } }), &["agentId"])
}

pub(super) fn schema_save_team_flow(_locale: Locale) -> Value {
    obj_schema(
        json!({ "teamId": { "type": "string" }, "draft": { "type": "object" } }),
        &["teamId", "draft"],
    )
}

pub(super) fn schema_set_final_validation(_locale: Locale) -> Value {
    obj_schema(
        json!({ "teamId": { "type": "string" }, "mode": { "type": "string" } }),
        &["teamId", "mode"],
    )
}

pub(super) fn schema_set_judge_full_flow(_locale: Locale) -> Value {
    obj_schema(
        json!({ "teamId": { "type": "string" }, "enabled": { "type": "boolean" } }),
        &["teamId", "enabled"],
    )
}

pub(super) fn schema_save_orchestration_settings(_locale: Locale) -> Value {
    obj_schema(json!({ "settings": { "type": "object" } }), &["settings"])
}

pub(super) fn schema_save_provider(_locale: Locale) -> Value {
    obj_schema(json!({ "config": { "type": "object" } }), &["config"])
}

pub(super) fn schema_read_tweet(_locale: Locale) -> Value {
    obj_schema(
        json!({ "url": { "type": "string", "description": "Tweet URL from x.com or twitter.com" } }),
        &["url"],
    )
}

pub(super) fn schema_configure_connector(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "name": { "type": "string", "description": "Display name of the connector (e.g. Context7, Postgres, Figma)" },
            "id": { "type": "string", "description": "Optional slug identifier" },
            "transport": { "type": "string", "enum": ["stdio", "http"] },
            "url": { "type": "string", "description": "Server URL for HTTP/SSE transport" },
            "command": { "type": "string", "description": "Executable command for stdio transport (e.g. npx, uvx, node)" },
            "args": { "type": "array", "items": { "type": "string" } },
            "env": { "type": "object" },
            "secrets": { "type": "object" },
            "bearerKey": { "type": "string" },
            "defaultEnabled": { "type": "boolean" },
            "enableInProject": { "type": "boolean" },
            "test": { "type": "boolean" },
        }),
        &["name"],
    )
}

pub(super) fn schema_inspect_cli(_locale: Locale) -> Value {
    obj_schema(json!({ "command": { "type": "string" } }), &["command"])
}

pub(super) fn schema_test_provider_config(_locale: Locale) -> Value {
    obj_schema(
        json!({ "config": { "type": "object" }, "model": { "type": "string" } }),
        &["config"],
    )
}

pub(super) fn schema_create_channel(_locale: Locale) -> Value {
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

pub(super) fn schema_update_channel(_locale: Locale) -> Value {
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

pub(super) fn schema_delete_channel(_locale: Locale) -> Value {
    obj_schema(
        json!({ "projectId": { "type": "integer" }, "id": { "type": "integer" } }),
        &["projectId", "id"],
    )
}

pub(super) fn schema_set_setting(_locale: Locale) -> Value {
    obj_schema(
        json!({ "key": { "type": "string" }, "value": { "type": "string" } }),
        &["key", "value"],
    )
}

pub(super) fn schema_artifact_ref(_locale: Locale) -> Value {
    obj_schema(
        json!({ "projectId": { "type": "integer" }, "id": { "type": "string" } }),
        &["projectId", "id"],
    )
}

pub(super) fn artifact_kind_names() -> Vec<&'static str> {
    ARTIFACT_KINDS.iter().map(|kind| kind.kind).collect()
}

pub(super) fn schema_artifact_create(locale: Locale) -> Value {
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
            "tags": { "type": "array", "items": { "type": "string" } },
            "author": { "type": "string" },
            "groupId": { "type": "string" },
        }),
        &["projectId", "kind", "title"],
    )
}

pub(super) fn schema_artifact_update(_locale: Locale) -> Value {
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
            "groupId": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(super) fn schema_artifact_group_create(_locale: Locale) -> Value {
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

pub(super) fn schema_artifact_group_update(_locale: Locale) -> Value {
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

pub(super) fn schema_assign_artifacts_group(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "artifactIds": { "type": "array", "items": { "type": "string" } },
            "groupId": { "type": "string" },
        }),
        &["projectId", "artifactIds"],
    )
}

pub(super) fn schema_list_project_files(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "query": { "type": "string" },
            "limit": { "type": "integer", "minimum": 1, "maximum": 200 },
        }),
        &["projectId"],
    )
}

pub(super) fn schema_artifact_check(_locale: Locale) -> Value {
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

pub(super) fn schema_set_artifact_criterion(_locale: Locale) -> Value {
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

pub(super) fn schema_web_search(locale: Locale) -> Value {
    obj_schema(
        json!({
            "query": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.webSearchQuery"),
            },
            "projectId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.optionalBoundProjectId"),
            },
        }),
        &["query"],
    )
}

pub(super) fn schema_firecrawl(locale: Locale) -> Value {
    obj_schema(
        json!({
            "tool": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.firecrawlTool"),
            },
            "arguments": {
                "type": "object",
                "description": text(locale, "dispatcher.schemas.firecrawlArguments"),
            },
            "projectId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.optionalBoundProjectId"),
            },
        }),
        &["tool"],
    )
}

pub(super) fn schema_save_item_plan(locale: Locale) -> Value {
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

pub(super) fn schema_update_item_plan(locale: Locale) -> Value {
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

pub(super) fn schema_import_plan(locale: Locale) -> Value {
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

pub(super) fn schema_erase_all_data(_locale: Locale) -> Value {
    obj_schema(json!({ "confirm": { "type": "boolean" } }), &["confirm"])
}

pub(super) fn schema_ask_btw(locale: Locale) -> Value {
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

pub(super) fn schema_plan_usage(locale: Locale) -> Value {
    obj_schema(
        json!({
            "providerId": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.planUsageProviderId"),
            }
        }),
        &[],
    )
}

pub(super) fn schema_get_turn_plan(locale: Locale) -> Value {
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

pub(super) fn schema_get_usage_analytics(locale: Locale) -> Value {
    obj_schema(
        json!({
            "days": {
                "type": "integer",
                "minimum": 1,
                "maximum": 367,
                "description": text(locale, "dispatcher.schemas.analyticsDays"),
            },
            "from": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.analyticsFrom"),
            },
            "to": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.analyticsTo"),
            },
            "timezone": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.analyticsTimezone"),
            },
            "projectId": { "type": "integer", "description": text(locale, "dispatcher.schemas.filterByProject") },
            "agentId": { "type": "string", "description": text(locale, "dispatcher.schemas.filterByAgent") },
            "providerId": { "type": "string", "description": text(locale, "dispatcher.schemas.filterByProvider") },
        }),
        &[],
    )
}

pub(super) fn schema_global_search(locale: Locale) -> Value {
    obj_schema(
        json!({
            "query": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.globalSearchQuery"),
            },
            "projectId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.globalSearchProjectId"),
            },
            "kinds": {
                "type": "array",
                "items": {
                    "type": "string",
                    "enum": ["projects", "agents", "cards", "plans", "artifacts", "memories", "messages"]
                },
                "description": text(locale, "dispatcher.schemas.globalSearchKinds"),
            },
            "limit": {
                "type": "integer",
                "minimum": 1,
                "maximum": 100,
                "description": text(locale, "dispatcher.schemas.globalSearchLimit"),
            },
            "cursor": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.paginationCursor"),
            },
            "offset": {
                "type": "integer",
                "minimum": 0,
                "description": text(locale, "dispatcher.schemas.optionalOffset"),
            },
        }),
        &["query"],
    )
}

pub(super) fn schema_command_search(locale: Locale) -> Value {
    obj_schema(
        json!({
            "query": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.commandSearchQuery"),
            },
            "queries": {
                "type": "array",
                "items": { "type": "string" },
                "description": text(locale, "dispatcher.schemas.commandSearchQueries"),
            },
            "domain": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.commandSearchDomain"),
            },
            "limit": {
                "type": "integer",
                "minimum": 1,
                "maximum": 10,
                "description": text(locale, "dispatcher.schemas.commandSearchLimit"),
            },
        }),
        &[],
    )
}

pub(super) fn schema_history_search(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.mcpProjectId"),
            },
            "query": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.historySearchQuery"),
            },
            "agent": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.historySearchAgent"),
            },
            "channelId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.optionalChannelId"),
            },
            "cardId": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.optionalCardIdFilter"),
            },
            "limit": {
                "type": "integer",
                "minimum": 1,
                "maximum": 10,
                "description": text(locale, "dispatcher.schemas.historySearchLimit"),
            },
        }),
        &["query"],
    )
}

pub(super) fn schema_history_read(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.mcpProjectId"),
            },
            "messageId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.historyReadMessageId"),
            },
            "beforeMessageId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.historyReadBeforeMessageId"),
            },
            "cursor": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.historyReadCursor"),
            },
            "limit": {
                "type": "integer",
                "minimum": 1,
                "maximum": 20,
                "description": text(locale, "dispatcher.schemas.historyReadLimit"),
            },
            "offset": {
                "type": "integer",
                "minimum": 0,
                "description": text(locale, "dispatcher.schemas.historyReadOffset"),
            },
            "agent": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.historyReadAgent"),
            },
            "channelId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.optionalChannelId"),
            },
            "cardId": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.optionalCardIdFilter"),
            },
            "includeWorkSteps": {
                "type": "boolean",
                "description": text(locale, "dispatcher.schemas.historyReadIncludeWorkSteps"),
            },
            "workStepsOffset": {
                "type": "integer",
                "minimum": 0,
                "description": text(locale, "dispatcher.schemas.historyReadWorkStepsOffset"),
            },
        }),
        &[],
    )
}

pub(super) fn schema_list_turn_work_steps(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": {
                "type": "integer",
                "description": text(locale, "dispatcher.schemas.mcpProjectId"),
            },
            "agent": { "type": "string", "description": text(locale, "dispatcher.schemas.optionalAgentFilter") },
            "cardId": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.optionalCardIdFilter"),
            },
            "limit": {
                "type": "integer",
                "minimum": 1,
                "maximum": 50,
                "description": text(locale, "dispatcher.schemas.workStepsLimit"),
            },
            "offset": {
                "type": "integer",
                "minimum": 0,
                "description": text(locale, "dispatcher.schemas.paginationOffset"),
            },
        }),
        &[],
    )
}

pub(super) fn schema_run_memory_review(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer", "description": text(locale, "dispatcher.schemas.projectId") },
            "agent": { "type": "string", "description": text(locale, "dispatcher.schemas.memoryReviewAgent") },
            "cardId": { "type": "string", "description": text(locale, "dispatcher.schemas.memoryReviewCardId") },
            "trigger": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.memoryReviewTrigger"),
            },
        }),
        &["projectId"],
    )
}

pub(super) fn schema_list_learning_suggestions(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer", "description": text(locale, "dispatcher.schemas.optionalProjectFilter") },
            "status": {
                "type": "string",
                "enum": ["pending", "applied", "dismissed"],
                "description": text(locale, "dispatcher.schemas.optionalStatusFilter"),
            },
        }),
        &[],
    )
}

pub(super) fn schema_apply_learning_suggestion(locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string", "description": text(locale, "dispatcher.schemas.learningSuggestionId") },
            "scope": {
                "type": "string",
                "enum": ["project", "global"],
                "description": text(locale, "dispatcher.schemas.learningSuggestionScope"),
            },
        }),
        &["id"],
    )
}

pub(super) fn schema_stop_agent_turn(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer", "description": text(locale, "dispatcher.schemas.projectId") },
            "agent": { "type": "string", "description": text(locale, "dispatcher.schemas.activeTurnAgentId") },
            "itemId": { "type": "string", "description": text(locale, "dispatcher.schemas.optionalTurnCardId") },
        }),
        &["projectId", "agent"],
    )
}

pub(super) fn schema_dismiss_decision(locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "integer", "description": text(locale, "dispatcher.schemas.dismissDecisionId") },
        }),
        &["id"],
    )
}

pub(super) fn schema_task_card(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "executionId": { "type": "integer" },
        }),
        &["projectId", "itemId"],
    )
}

pub(super) fn schema_task_run(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
        }),
        &["projectId", "itemId"],
    )
}

pub(super) fn schema_stage_review_gate(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "stageId": { "type": "string" },
            "enabled": { "type": "boolean" },
        }),
        &["projectId", "stageId", "enabled"],
    )
}

pub(super) fn schema_optional_project_id(_locale: Locale) -> Value {
    obj_schema(json!({ "projectId": { "type": "integer" } }), &[])
}
