use serde::Deserialize;
use serde_json::{json, Value};

use tauri::AppHandle;

use crate::commands::dispatcher;
use crate::commands::entity_card::artifact_entity_card_from_json;
use crate::i18n::{format, text, Locale};

use super::agent_view;
use super::registry::{Binding, ToolRegistry};
use super::tools;
use super::SERVER_NAME;

const CREATE_ARTIFACT_COMMAND: &str = "create_artifact";
const JSONRPC_VERSION: &str = "2.0";
const LATEST_PROTOCOL_VERSION: &str = "2025-06-18";
const SUPPORTED_PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

pub enum Reply {
    Json(Value),
    Accepted,
}

#[derive(Deserialize)]
struct Request {
    method: String,
    #[serde(default)]
    id: Option<Value>,
    #[serde(default)]
    params: Option<Value>,
}

pub async fn handle(
    body: &[u8],
    tools: &ToolRegistry,
    binding: &Binding,
    app: Option<&AppHandle>,
) -> Reply {
    let locale = app.map(crate::i18n::locale_from_app).unwrap_or_default();
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return failure(Value::Null, PARSE_ERROR, text(locale, "mcpProtocol.invalidJson"));
    };
    let Ok(request) = serde_json::from_value::<Request>(message) else {
        return failure(Value::Null, INVALID_REQUEST, text(locale, "mcpProtocol.invalidRequest"));
    };
    // Sem id é notificação: ninguém espera resposta, nem mesmo de erro.
    let Some(id) = request.id else {
        return Reply::Accepted;
    };
    match request.method.as_str() {
        "initialize" => success(id, initialize_result(request.params.as_ref())),
        "ping" => success(id, json!({})),
        "tools/list" => success(
            id,
            json!({ "tools": tools.definitions_for(binding.scope, binding.shell.is_some(), locale) }),
        ),
        "tools/call" => call_tool(id, request.params.as_ref(), binding, app, locale).await,
        "commands/list" => {
            let domain = request
                .params
                .as_ref()
                .and_then(|params| params.get("domain"))
                .and_then(Value::as_str);
            let commands: Vec<Value> = dispatcher::list_commands_for_locale(domain, locale)
                .into_iter()
                .filter(|cmd| {
                    let dom = cmd.get("domain").and_then(Value::as_str).unwrap_or_default();
                    let name = cmd.get("name").and_then(Value::as_str).unwrap_or_default();
                    binding.scope.allows_command(dom, name)
                })
                .collect();
            success(id, json!({ "commands": commands }))
        }
        "commands/call" => call_app_command(id, request.params.as_ref(), binding, app, locale).await,
        other => failure(id, METHOD_NOT_FOUND, &named(locale, "unknownMethod", other)),
    }
}

fn named(locale: Locale, key: &str, name: &str) -> String {
    format(locale, &format!("mcpProtocol.{key}"), &[("name", name)])
}

pub(super) fn body_too_large(locale: Locale, max_megabytes: usize) -> Value {
    let message = format(locale, "mcpProtocol.bodyTooLarge", &[("max", &max_megabytes.to_string())]);
    failure_body(Value::Null, INVALID_REQUEST, &message)
}

fn initialize_result(params: Option<&Value>) -> Value {
    let requested = params
        .and_then(|params| params.get("protocolVersion"))
        .and_then(Value::as_str);
    let version = requested
        .filter(|version| SUPPORTED_PROTOCOL_VERSIONS.contains(version))
        .unwrap_or(LATEST_PROTOCOL_VERSION);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION") },
    })
}

fn call_target(params: Option<&Value>) -> Option<(&str, &Value)> {
    let name = params?.get("name")?.as_str()?;
    let arguments = params
        .and_then(|params| params.get("arguments"))
        .unwrap_or(&Value::Null);
    Some((name, arguments))
}

async fn call_tool(
    id: Value,
    params: Option<&Value>,
    binding: &Binding,
    app: Option<&AppHandle>,
    locale: Locale,
) -> Reply {
    let Some((name, arguments)) = call_target(params) else {
        return failure(id, INVALID_PARAMS, text(locale, "mcpProtocol.toolNameMissing"));
    };
    let Some(app) = app else {
        return failure(id, INVALID_PARAMS, &named(locale, "unknownTool", name));
    };
    if name == tools::APP_COMMAND_CALL {
        return call_meta_app_command(id, arguments, binding, app, locale).await;
    }
    if name == tools::SHELL {
        return success(id, tools::shell::call(app, binding, arguments).await);
    }
    if let Some(result) = tools::call(app, binding, name, arguments) {
        return success(id, result);
    }
    match dispatch_as_agent(app, binding, name, arguments.clone()).await {
        Some(outcome) => success(id, command_reply(outcome)),
        None => failure(id, INVALID_PARAMS, &named(locale, "unknownTool", name)),
    }
}

// Artefato criado por comando do app aparece na conversa como cartão, igual ao da tool `artifact`.
async fn dispatch_as_agent(
    app: &AppHandle,
    binding: &Binding,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, String>> {
    let canonical = name.strip_prefix(dispatcher::APP_PREFIX).unwrap_or(name);
    if let Some(domain) = dispatcher::command_domain(canonical) {
        if !binding.scope.allows_command(domain, canonical) {
            let locale = crate::i18n::locale_from_app(app);
            let denied = crate::i18n::format(
                locale,
                "dispatcher.errors.workerCommandDenied",
                &[("command", canonical), ("domains", &tools::WORKER_COMMAND_DOMAINS.join(", "))],
            );
            return Some(Err(denied));
        }
    }
    let requested = arguments.clone();
    let origin = binding.origin();
    let bound_project = (binding.project_id > 0).then_some(binding.project_id);
    let outcome = dispatcher::dispatch_for_project(
        app,
        Some(&binding.agent),
        bound_project,
        Some(&origin),
        name,
        arguments,
    )
    .await?;
    if canonical == CREATE_ARTIFACT_COMMAND {
        if let Some(marker) = outcome.as_ref().ok().and_then(artifact_entity_card_from_json) {
            binding.slot.lock().confirmations.push(marker);
        }
    }
    Some(outcome.and_then(|value| agent_view::project(app, binding.project_id, canonical, &requested, value)))
}

async fn call_meta_app_command(
    id: Value,
    arguments: &Value,
    binding: &Binding,
    app: &AppHandle,
    locale: Locale,
) -> Reply {
    let Some(target_name) = arguments.get("name").and_then(Value::as_str) else {
        return failure(
            id,
            INVALID_PARAMS,
            text(locale, "mcpProtocol.metaCommandNameMissing"),
        );
    };
    let target_args = arguments
        .get("arguments")
        .filter(|value| !value.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    match dispatch_as_agent(app, binding, target_name, target_args).await {
        Some(outcome) => success(id, command_reply(outcome)),
        None => success(
            id,
            command_reply(Err(named(locale, "unknownCommand", target_name))),
        ),
    }
}

async fn call_app_command(
    id: Value,
    params: Option<&Value>,
    binding: &Binding,
    app: Option<&AppHandle>,
    locale: Locale,
) -> Reply {
    let Some((name, arguments)) = call_target(params) else {
        return failure(id, INVALID_PARAMS, text(locale, "mcpProtocol.commandNameMissing"));
    };
    let Some(app) = app else {
        return failure(id, INVALID_PARAMS, &named(locale, "unknownCommand", name));
    };
    match dispatch_as_agent(app, binding, name, arguments.clone()).await {
        Some(outcome) => success(id, command_reply(outcome)),
        None => failure(id, INVALID_PARAMS, &named(locale, "unknownCommand", name)),
    }
}

fn command_reply(outcome: Result<Value, String>) -> Value {
    match outcome {
        Ok(value) => {
            let text = match value {
                Value::Null => "OK".to_string(),
                Value::String(text) => text,
                other => serde_json::to_string(&other).unwrap_or_else(|_| other.to_string()),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": false })
        }
        Err(message) => {
            let err = crate::commands::error::CommandError::classify_message(message);
            json!({
                "content": [{ "type": "text", "text": err.message }],
                "structuredError": { "code": err.code, "message": err.message },
                "isError": true
            })
        }
    }
}

fn success(id: Value, result: Value) -> Reply {
    Reply::Json(json!({ "jsonrpc": JSONRPC_VERSION, "id": id, "result": result }))
}

fn failure(id: Value, code: i64, message: &str) -> Reply {
    Reply::Json(failure_body(id, code, message))
}

fn failure_body(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "error": { "code": code, "message": message },
    })
}
