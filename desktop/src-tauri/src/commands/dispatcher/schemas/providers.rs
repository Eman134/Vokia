use serde_json::{json, Value};

use crate::i18n::{text, Locale};

use super::common::obj_schema;

pub(in crate::commands::dispatcher) fn schema_update_builtin_llm(locale: Locale) -> Value {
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
            "economyModel": {
                "type": ["object", "null"],
                "description": text(locale, "dispatcher.schemas.economyModel"),
                "properties": {
                    "cli": { "type": "string" },
                    "modelTier": { "type": ["string", "null"], "enum": ["basic", "intermediate", "advanced", null] },
                    "model": { "type": ["string", "null"] },
                    "reasoningEffort": { "type": ["string", "null"] },
                },
                "required": ["cli"],
            },
            "followDefaultLlm": {
                "type": "boolean",
                "description": text(locale, "dispatcher.schemas.followDefaultLlm"),
            },
        }),
        &["agent"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_active_llm(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_set_provider_enabled(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_save_provider(_locale: Locale) -> Value {
    obj_schema(json!({ "config": { "type": "object" } }), &["config"])
}

pub(in crate::commands::dispatcher) fn schema_configure_connector(_locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_inspect_cli(_locale: Locale) -> Value {
    obj_schema(json!({ "command": { "type": "string" } }), &["command"])
}

pub(in crate::commands::dispatcher) fn schema_test_provider_config(_locale: Locale) -> Value {
    obj_schema(
        json!({ "config": { "type": "object" }, "model": { "type": "string" } }),
        &["config"],
    )
}

pub(in crate::commands::dispatcher) fn schema_plan_usage(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_get_usage_analytics(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_start_provider_login(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string" },
            "flowId": { "type": ["string", "null"] },
            "apiKey": { "type": ["string", "null"] },
        }),
        &["id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_submit_provider_login_code(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string" },
            "code": { "type": "string" },
        }),
        &["id", "code"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_provider_env(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string" },
            "key": { "type": "string" },
            "value": { "type": "string" },
            "sensitive": { "type": "boolean" },
        }),
        &["id", "key", "value"],
    )
}

pub(in crate::commands::dispatcher) fn schema_delete_provider_env(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "string" },
            "key": { "type": "string" },
        }),
        &["id", "key"],
    )
}

pub(in crate::commands::dispatcher) fn schema_transcribe_audio(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": ["integer", "null"] },
            "audioBase64": { "type": ["string", "null"] },
            "filePath": { "type": ["string", "null"] },
            "attachmentId": { "type": ["string", "null"] },
            "hintExt": { "type": ["string", "null"] },
            "model": { "type": ["string", "null"] },
            "language": { "type": ["string", "null"] },
        }),
        &[],
    )
}

pub(in crate::commands::dispatcher) fn schema_provider_setup(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "cliName": { "type": "string" },
            "command": { "type": "string" },
            "helpText": { "type": "string" },
        }),
        &["cliName", "command", "helpText"],
    )
}

pub(in crate::commands::dispatcher) fn schema_whisper_model(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "model": { "type": "string" },
        }),
        &["model"],
    )
}
