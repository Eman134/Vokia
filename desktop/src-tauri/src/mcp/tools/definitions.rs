use super::names::{
    APP_COMMANDS_LIST, APP_COMMAND_CALL, ARTIFACT, ARTIFACT_OPS, ARTIFACT_SET_CRITERION,
    BACKLOG_ADD_LABEL, BACKLOG_ARCHIVE_ITEM, BACKLOG_DELETE_ITEM, BACKLOG_REMOVE_LABEL,
    BACKLOG_RESTORE_ITEM, BACKLOG_SET_RESPONSIBLE, COMMAND_DOMAINS, CREATE_CARD, DELEGATE,
    FIRECRAWL, GET_VARIABLES, LIST_BACKLOG, LIST_MOVEMENTS,
    MEMORY_GRAPH_QUERY, MEMORY_GRAPH_SAVE, MOVE_CARD, OP_APPEND, OP_SET, POST_CHANNEL_MESSAGE,
    PROPOSE_REQUEST, READ_CARD, REPORT_PROBLEM, REQUEST_DECISION, SAVE_ITEM_PLAN, SET_VARIABLE,
    SHELL, SUBMIT_FOR_REVIEW, UPDATE_CARD,
};
use super::texts::{
    MAX_DELEGATIONS_PER_REPLY, MAX_TITLE_CHARS, PROBLEM_MAX_CHARS, TOOL_TEXT_PREFIX,
};
use crate::db::AGENT_FORBIDDEN_COLUMNS;
use crate::db::{ARTIFACT_KINDS, KIND_LINK};
use crate::db::BACKLOG_LABEL_MAX_CHARS;
use crate::db::BACKLOG_PRIORITIES;
use crate::db::BOARD_COLUMNS;
use crate::db::PLAN_STATES;
use crate::db::REQUEST_KIND_VALUES;
use crate::db::WHEN_EVENT_VALUES;
use crate::events::DecisionKind;
use crate::i18n::format;
use crate::i18n::text;
use crate::i18n::Locale;
use crate::orchestrator::delegation_brief::DONE_MAX_CHARS;
use crate::orchestrator::delegation_brief::LIMITS_MAX_CHARS;
use crate::orchestrator::delegation_brief::RETURNS_MAX_CHARS;
use crate::orchestrator::delegation_brief::TASK_MAX_CHARS;
use crate::orchestrator::delegation_brief::WHAT_MAX_CHARS;
use crate::orchestrator::delegation_brief::WHEN_MAX_CHARS;
use crate::orchestrator::delegation_brief::WHERE_MAX_CHARS;
use crate::orchestrator::delegation_brief::WHY_MAX_CHARS;
use crate::plan_proposal::plan_protocol_hint;
use crate::state::MAX_DELEGATION_PING_SECS;
use crate::state::MIN_DELEGATION_PING_SECS;
use serde_json::json;
use serde_json::Value;

pub fn definitions(locale: Locale) -> Vec<Value> {
    let mut definitions = backlog_tools(locale);
    definitions.extend(coordination_tools(locale));
    definitions.extend(artifact_tools(locale));
    definitions.extend(channel_tools(locale));
    definitions.extend(system_tools(locale));
    definitions
}

pub(super) fn backlog_tools(locale: Locale) -> Vec<Value> {
    let movable: Vec<&str> = BOARD_COLUMNS
        .iter()
        .copied()
        .filter(|column| !AGENT_FORBIDDEN_COLUMNS.contains(column))
        .collect();
    vec![
        tool(
            locale,
            LIST_BACKLOG,
            json!({ "column": { "type": "string", "enum": BOARD_COLUMNS } }),
            &[],
        ),
        tool(
            locale,
            READ_CARD,
            json!({ "id": { "type": "string" } }),
            &["id"],
        ),
        tool(
            locale,
            CREATE_CARD,
            json!({
                "title": { "type": "string", "maxLength": MAX_TITLE_CHARS },
                "description": { "type": "string" },
                "priority": { "type": "string", "enum": BACKLOG_PRIORITIES },
                "flow": { "type": "string", "description": param(locale, CREATE_CARD, "flow") },
            }),
            &["title"],
        ),
        tool(
            locale,
            MOVE_CARD,
            json!({
                "id": { "type": "string" },
                "column": { "type": "string", "enum": movable },
            }),
            &["id", "column"],
        ),
        tool(
            locale,
            UPDATE_CARD,
            json!({
                "id": { "type": "string" },
                "title": { "type": "string", "maxLength": MAX_TITLE_CHARS },
                "description": { "type": "string" },
                "effort": { "type": "integer", "enum": [1, 2, 3, 5, 8, 13], "description": param(locale, UPDATE_CARD, "effort") },
                "execution_style": { "type": "string", "enum": ["team", "solo"] },
                "completed_stage_ids": { "type": "array", "items": { "type": "string" } },
            }),
            &["id"],
        ),
        tool(
            locale,
            BACKLOG_ADD_LABEL,
            json!({
                "item_id": { "type": "string" },
                "label": { "type": "string", "maxLength": BACKLOG_LABEL_MAX_CHARS },
            }),
            &["item_id", "label"],
        ),
        tool(
            locale,
            BACKLOG_REMOVE_LABEL,
            json!({
                "item_id": { "type": "string" },
                "label": { "type": "string" },
            }),
            &["item_id", "label"],
        ),
        tool(
            locale,
            BACKLOG_SET_RESPONSIBLE,
            json!({
                "item_id": { "type": "string" },
                "agent": { "type": "string" },
                "public_id": { "type": "string", "description": param(locale, BACKLOG_SET_RESPONSIBLE, "public_id") },
                "execution_style": { "type": "string", "enum": ["team", "solo"] },
            }),
            &["item_id", "agent"],
        ),
        tool(
            locale,
            SUBMIT_FOR_REVIEW,
            json!({
                "item_id": { "type": "string", "description": param(locale, SUBMIT_FOR_REVIEW, "item_id") },
                "note": { "type": "string", "description": param(locale, SUBMIT_FOR_REVIEW, "note") },
            }),
            &[],
        ),
        tool(
            locale,
            BACKLOG_ARCHIVE_ITEM,
            json!({ "item_id": { "type": "string" } }),
            &["item_id"],
        ),
        tool(
            locale,
            BACKLOG_RESTORE_ITEM,
            json!({ "item_id": { "type": "string" } }),
            &["item_id"],
        ),
        tool(
            locale,
            BACKLOG_DELETE_ITEM,
            json!({ "item_id": { "type": "string" } }),
            &["item_id"],
        ),
    ]
}

pub(super) fn coordination_tools(locale: Locale) -> Vec<Value> {
    let decision_kinds = decision_kind_names();
    vec![
        tool(
            locale,
            REQUEST_DECISION,
            json!({
                "kind": { "type": "string", "enum": decision_kinds },
                "title": { "type": "string" },
                "detail": { "type": "string" },
                "options": { "type": "array", "items": { "type": "string" } },
                "questions": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "title": { "type": "string" },
                            "options": { "type": "array", "items": { "type": "string" } },
                            "multi": { "type": "boolean" },
                            "recommended": { "type": "string" },
                        },
                        "required": ["title"],
                    },
                },
            }),
            &["kind", "title"],
        ),
        tool(
            locale,
            PROPOSE_REQUEST,
            json!({
                "title": { "type": "string", "maxLength": MAX_TITLE_CHARS },
                "detail": { "type": "string" },
            }),
            &["title"],
        ),
        tool(
            locale,
            DELEGATE,
            json!({
                "agent": { "type": "string", "description": param(locale, DELEGATE, "agent") },
                "what": { "type": "string", "maxLength": WHAT_MAX_CHARS },
                "why": { "type": "string", "maxLength": WHY_MAX_CHARS },
                "where": { "type": "string", "maxLength": WHERE_MAX_CHARS },
                "when": { "type": "string", "maxLength": WHEN_MAX_CHARS },
                "task": { "type": "string", "maxLength": TASK_MAX_CHARS },
                "done": { "type": "string", "maxLength": DONE_MAX_CHARS },
                "limits": { "type": "string", "maxLength": LIMITS_MAX_CHARS },
                "returns": { "type": "string", "maxLength": RETURNS_MAX_CHARS },
                "kind": { "type": "string", "enum": REQUEST_KIND_VALUES },
                "event": { "type": "string", "enum": WHEN_EVENT_VALUES },
                "item_id": { "type": "string" },
                "ping_seconds": { "type": "integer", "minimum": MIN_DELEGATION_PING_SECS, "maximum": MAX_DELEGATION_PING_SECS },
                "notify": { "type": "boolean" },
            }),
            &["agent", "task"],
        ),
        tool(locale, GET_VARIABLES, json!({}), &[]),
        tool(
            locale,
            SET_VARIABLE,
            json!({
                "name": { "type": "string" },
                "op": { "type": "string", "enum": [OP_SET, OP_APPEND] },
                "value": { "type": ["string", "integer"] },
                "share": { "type": "boolean" },
            }),
            &["name", "op", "value"],
        ),
    ]
}

pub(super) fn artifact_tools(locale: Locale) -> Vec<Value> {
    // Link nasce de import_artifact_link, que extrai a página; esta ferramenta não recebe URL.
    let artifact_kinds: Vec<&str> =
        ARTIFACT_KINDS.iter().map(|kind| kind.kind).filter(|kind| *kind != KIND_LINK).collect();
    vec![
        tool(
            locale,
            SAVE_ITEM_PLAN,
            json!({
                "item_id": { "type": "string" },
                "state": { "type": "string", "enum": PLAN_STATES },
                "public_id": { "type": "string", "description": param(locale, SAVE_ITEM_PLAN, "public_id") },
                "proposal": { "type": "string", "description": param(locale, SAVE_ITEM_PLAN, "proposal") },
                "plan": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "name": { "type": "string" },
                        "meta": { "type": "string" },
                    },
                },
                "agent": { "type": "string" },
            }),
            &["item_id", "state"],
        ),
        tool(
            locale,
            ARTIFACT_SET_CRITERION,
            json!({
                "artifact_id": { "type": "string" },
                "criterion_id": { "type": "string" },
                "done": { "type": "boolean" },
                "blocked": { "type": "boolean" },
                "blocked_reason": { "type": "string" },
            }),
            &["artifact_id", "criterion_id"],
        ),
        tool(
            locale,
            ARTIFACT,
            json!({
                "op": { "type": "string", "enum": ARTIFACT_OPS },
                "id": { "type": "string" },
                "kind": { "type": "string", "enum": artifact_kinds },
                "title": { "type": "string" },
                "summary": { "type": "string" },
                "body": { "type": "string" },
                "file_path": { "type": "string" },
                "tags": { "type": "array", "items": { "type": "string" } },
                "index": { "type": "integer" },
                "done": { "type": "boolean" },
                "expected_updated_at": { "type": "integer" },
            }),
            &["op"],
        ),
    ]
}

pub(super) fn channel_tools(locale: Locale) -> Vec<Value> {
    vec![
        tool(locale, LIST_MOVEMENTS, json!({}), &[]),
        tool(
            locale,
            POST_CHANNEL_MESSAGE,
            json!({
                "channel": { "type": "string" },
                "text": { "type": "string" },
            }),
            &["channel", "text"],
        ),
        tool(
            locale,
            MEMORY_GRAPH_QUERY,
            json!({
                "query": { "type": "string" },
                "limit": { "type": "integer" },
                "intent": { "type": "string", "enum": ["why", "dependencies", "change"] },
            }),
            &["query"],
        ),
        tool(
            locale,
            MEMORY_GRAPH_SAVE,
            json!({
                "fact": { "type": "string" },
                "category": { "type": "string", "description": param(locale, MEMORY_GRAPH_SAVE, "category") },
                "keywords": { "type": "array", "items": { "type": "string" }, "description": param(locale, MEMORY_GRAPH_SAVE, "keywords") },
                "files": { "type": "array", "items": { "type": "string" } },
                "card_id": { "type": "string" },
                "relations": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "to": { "type": "string" },
                            "predicate": { "type": "string", "enum": ["depends_on", "part_of", "contradicts", "decided_for"] },
                        },
                    },
                },
            }),
            &["fact"],
        ),
        tool(
            locale,
            REPORT_PROBLEM,
            json!({
                "problem": { "type": "string", "maxLength": PROBLEM_MAX_CHARS },
                "item_id": { "type": "string" },
            }),
            &["problem"],
        ),
    ]
}

pub(super) fn system_tools(locale: Locale) -> Vec<Value> {
    vec![
        // Sem execução em `call`: o protocolo repassa ao dispatcher, que pede o consentimento.
        tool(
            locale,
            FIRECRAWL,
            json!({ "tool": { "type": "string" }, "arguments": { "type": "object" } }),
            &["tool"],
        ),
        // Sem execução em `call`: é assíncrona e o protocolo a chama direto, com a pasta e as autorizações do Binding.
        tool(
            locale,
            SHELL,
            json!({
                "commands": { "type": "array", "items": { "type": "string" }, "maxItems": super::shell::MAX_COMMANDS },
                "timeoutMs": { "type": "integer" },
            }),
            &["commands"],
        ),
        tool(
            locale,
            APP_COMMANDS_LIST,
            json!({ "domain": { "type": "string", "enum": COMMAND_DOMAINS } }),
            &[],
        ),
        tool(
            locale,
            APP_COMMAND_CALL,
            json!({
                "name": { "type": "string" },
                "arguments": { "type": "object" },
            }),
            &["name"],
        ),
    ]
}

pub(super) fn param(locale: Locale, tool: &str, field: &str) -> &'static str {
    text(locale, &format!("{TOOL_TEXT_PREFIX}.{tool}.params.{field}"))
}

pub(in crate::mcp) fn decision_kind_names() -> Vec<&'static str> {
    DecisionKind::ALL
        .into_iter()
        .map(DecisionKind::as_str)
        .collect()
}

pub(super) fn tool(locale: Locale, name: &str, properties: Value, required: &[&str]) -> Value {
    let max_delegations = MAX_DELEGATIONS_PER_REPLY.to_string();
    let description = format(
        locale,
        &format!("{TOOL_TEXT_PREFIX}.{name}.description"),
        &[
            ("max", &max_delegations),
            ("planHint", plan_protocol_hint(locale)),
        ],
    );
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
    })
}

// Nomes e schemas não dependem do idioma; só as descrições mudam.
pub(crate) fn is_tool(name: &str) -> bool {
    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        definitions(Locale::default())
            .into_iter()
            .filter_map(|def| def["name"].as_str().map(str::to_string))
            .collect()
    });
    names.iter().any(|known| known == name)
}
