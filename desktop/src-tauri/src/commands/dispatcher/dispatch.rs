use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::events::Agent;
use crate::i18n::{format, locale_from_app, text, Locale};
use crate::orchestrator::command_consent;
use crate::state::AppState;

use super::catalog::COMMANDS;
use super::policy::{CommandMeta, CommandPolicy, is_project_scoped};
use super::routes;

pub(crate) const APP_PREFIX: &str = "app:";

pub(super) fn ui_only_error(locale: Locale) -> &'static str {
    text(locale, "dispatcher.errors.uiOnly")
}

#[derive(Deserialize, Default)]
pub(super) struct ConfirmArgs {
    #[serde(default)]
    pub(super) confirm: bool,
}

pub(super) enum DispatchError {
    Parse(serde_json::Error),
    Message(String),
    UnknownCommand(String),
}

impl DispatchError {
    pub(super) fn localized(self, locale: Locale) -> String {
        match self {
            DispatchError::Parse(error) => format(
                locale,
                "dispatcher.errors.invalidArgs",
                &[("error", &error.to_string())],
            ),
            DispatchError::Message(message) => message,
            DispatchError::UnknownCommand(name) => {
                format(locale, "dispatcher.errors.unknownCommand", &[("name", &name)])
            }
        }
    }
}

// `caller` None é a interface do usuário, com permissão global; agentes passam o próprio id.
#[cfg_attr(not(test), allow(dead_code))]
pub async fn dispatch(
    app: &AppHandle,
    caller: Option<&Agent>,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, String>> {
    dispatch_for_project(app, caller, None, name, arguments).await
}

// Variante usada pelo servidor MCP para impor o `project_id` vinculado ao token do agente chamador.
pub async fn dispatch_for_project(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    name: &str,
    mut arguments: Value,
) -> Option<Result<Value, String>> {
    let locale = locale_from_app(app);
    let canonical = name.strip_prefix(APP_PREFIX).unwrap_or(name);
    let command = COMMANDS.iter().find(|command| command.name == canonical)?;
    if command.policy == CommandPolicy::UiOnly {
        return Some(Err(ui_only_error(locale).to_string()));
    }
    if let Err(error) = enforce_project_binding(command, bound_project_id, &mut arguments, locale) {
        return Some(Err(error));
    }
    if let Some(agent) = caller {
        if command.policy == CommandPolicy::ConfirmByUser {
            let project_id = bound_project_id
                .or_else(|| arguments.get("projectId").and_then(Value::as_i64))
                .unwrap_or(0);
            let state = app.state::<AppState>();
            let is_bypass =
                state.permissions.mode(project_id) == crate::permissions::ExecutionMode::Bypass;
            let has_session_approval =
                !is_bypass && command_consent::has_session_approval(&state, project_id, canonical, &arguments);
            if !is_bypass && !has_session_approval {
                let outcome = command_consent::request_confirmation(
                    app,
                    &state,
                    agent,
                    project_id,
                    canonical,
                    arguments,
                )
                .map(|decision_id| {
                    json!({
                        "status": "awaiting_user_confirmation",
                        "decisionId": decision_id,
                        "command": canonical,
                        "message": text(locale, "dispatcher.errors.confirmPending"),
                    })
                })
                .map_err(|error| error.to_string());
                return Some(outcome);
            }
            return Some(run(app, caller, bound_project_id, canonical, arguments).await);
        }
    }
    Some(run(app, caller, bound_project_id, canonical, arguments).await)
}

pub(crate) async fn run_approved(
    app: &AppHandle,
    project_id: i64,
    name: &str,
    arguments: Value,
) -> Result<Value, String> {
    run(app, None, Some(project_id), name, arguments).await
}

pub(super) fn cross_project_error(locale: Locale, command_name: &str, bound: i64, pid: i64) -> String {
    format(
        locale,
        "dispatcher.errors.crossProject",
        &[
            ("command", command_name),
            ("bound", &bound.to_string()),
            ("pid", &pid.to_string()),
        ],
    )
}

pub(super) fn enforce_project_binding(
    command: &CommandMeta,
    bound_project_id: Option<i64>,
    arguments: &mut Value,
    locale: Locale,
) -> Result<(), String> {
    let Some(bound) = bound_project_id else {
        return Ok(());
    };
    if arguments.is_null() {
        *arguments = json!({});
    }
    let Some(obj) = arguments.as_object_mut() else {
        return Err(format(
            locale,
            "dispatcher.errors.invalidArgs",
            &[("error", "expected JSON object")],
        ));
    };
    if let Some(pid) = obj.get("projectId").and_then(Value::as_i64) {
        if pid != bound {
            return Err(cross_project_error(locale, command.name, bound, pid));
        }
    } else if is_project_scoped(command.name) {
        obj.insert("projectId".into(), json!(bound));
    }
    if command.domain == "projects" {
        if let Some(pid) = obj.get("id").and_then(Value::as_i64) {
            if pid != bound {
                return Err(cross_project_error(locale, command.name, bound, pid));
            }
        }
    }
    Ok(())
}

pub(super) async fn run(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    name: &str,
    arguments: Value,
) -> Result<Value, String> {
    let locale = locale_from_app(app);
    run_inner(app, caller, bound_project_id, name, arguments)
        .await
        .map_err(|error| attach_schema_context(error.localized(locale), name, locale))
}

fn attach_schema_context(message: String, name: &str, locale: Locale) -> String {
    let Some(cmd) = COMMANDS.iter().find(|cmd| cmd.name == name) else {
        return message;
    };
    let schema = (cmd.schema)(locale);
    let has_props = schema
        .get("properties")
        .and_then(Value::as_object)
        .is_some_and(|props| !props.is_empty());
    if !has_props {
        return message;
    }
    let schema_json = serde_json::to_string_pretty(&schema).unwrap_or_else(|_| schema.to_string());
    let header = match locale {
        Locale::PtBr => format!("Schema esperado para `{name}` (envie apenas os campos necessários):"),
        Locale::EnUs => format!("Expected schema for `{name}` (send only the fields you need):"),
    };
    format!("{message}\n\n{header}\n{schema_json}")
}

pub(super) async fn run_inner(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    name: &str,
    arguments: Value,
) -> Result<Value, DispatchError> {
    routes::run_command(routes::CommandCall { app, caller, bound_project_id, name, arguments }).await
}
