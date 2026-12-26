use serde_json::{json, Value};

use crate::i18n::{text, Locale};

use super::common::obj_schema;

pub(in crate::commands::dispatcher) fn schema_web_search(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_firecrawl(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_search_workspace_files(locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "rootPath": { "type": ["string", "null"] },
            "query": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.workspaceSearchQuery"),
            },
            "maxResults": {
                "type": "integer",
                "minimum": 1,
                "maximum": 100,
                "description": text(locale, "dispatcher.schemas.workspaceSearchMaxResults"),
            },
        }),
        &["projectId", "query"],
    )
}

pub(in crate::commands::dispatcher) fn schema_find_symbol(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "rootPath": { "type": ["string", "null"] },
            "symbol": { "type": "string" },
            "maxResults": { "type": ["integer", "null"] },
            "maxFiles": { "type": ["integer", "null"] },
        }),
        &["projectId", "symbol"],
    )
}

pub(in crate::commands::dispatcher) fn schema_global_search(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_command_search(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_history_search(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_history_read(locale: Locale) -> Value {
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
            "messageRef": {
                "type": "string",
                "description": text(locale, "dispatcher.schemas.historyReadMessageRef"),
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

pub(in crate::commands::dispatcher) fn schema_list_turn_work_steps(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_run_memory_review(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_list_learning_suggestions(locale: Locale) -> Value {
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

pub(in crate::commands::dispatcher) fn schema_apply_learning_suggestion(locale: Locale) -> Value {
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
