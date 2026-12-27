use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::events::Agent;
use crate::i18n::{format, locale_from_app, text, Locale};
use crate::permissions::ExecutionOrigin;

use super::catalog::{BLOCKING_COMMANDS, COMMANDS};
use super::guard;
use super::policy::{CommandMeta, CommandPolicy};
use super::scope::Scope;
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
    dispatch_for_project(app, caller, None, None, name, arguments).await
}

// Variante usada pelo servidor MCP para impor o `project_id` vinculado ao token do agente chamador.
// `origin` é a tela em que o agente conversa: a confirmação aparece ali, não no card que o comando altera.
pub async fn dispatch_for_project(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    origin: Option<&ExecutionOrigin>,
    name: &str,
    mut arguments: Value,
) -> Option<Result<Value, String>> {
    let locale = locale_from_app(app);
    let canonical = name.strip_prefix(APP_PREFIX).unwrap_or(name);
    let command = COMMANDS.iter().find(|command| command.name == canonical)?;
    if command.policy == CommandPolicy::UiOnly {
        return Some(Err(ui_only_error(locale).to_string()));
    }
    if let Err(error) = enforce_project_binding(app, command, bound_project_id, &mut arguments, locale) {
        return Some(Err(error));
    }
    if let Some(agent) = caller {
        let project_id = bound_project_id
            .or_else(|| arguments.get("projectId").and_then(Value::as_i64))
            .unwrap_or(0);
        let screen = ExecutionOrigin { project_id, ..origin.cloned().unwrap_or_default() };
        if matches!(canonical, "delete_workspace_file" | "git_checkout_branch")
            && app.state::<crate::state::AppState>().permissions.mode(app, &screen)
                == crate::permissions::ExecutionMode::Planning
        {
            return Some(Err(text(locale, "planning.denial").to_string()));
        }
        if let Some(outcome) = guard::blocked(app, agent, &screen, command, &arguments) {
            return Some(outcome);
        }
        if command.policy == CommandPolicy::ConfirmByUser {
            return Some(run(app, caller, bound_project_id, Some(&screen), canonical, arguments).await);
        }
    }
    Some(run(app, caller, bound_project_id, origin, canonical, arguments).await)
}

pub(crate) async fn run_approved(
    app: &AppHandle,
    project_id: i64,
    name: &str,
    arguments: Value,
) -> Result<Value, String> {
    run(app, None, Some(project_id), None, name, arguments).await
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
    app: &AppHandle,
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
    } else if command.scope == Scope::Project {
        obj.insert("projectId".into(), json!(bound));
    }
    if let Scope::OwnedById(owner) = command.scope {
        if let Some(pid) = owner.project_id(app, obj.get("id"))?.filter(|pid| *pid != bound) {
            return Err(cross_project_error(locale, command.name, bound, pid));
        }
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
    origin: Option<&ExecutionOrigin>,
    name: &str,
    arguments: Value,
) -> Result<Value, String> {
    let locale = locale_from_app(app);
    let outcome = if BLOCKING_COMMANDS.contains(&name) {
        run_on_blocking_thread(app, caller, bound_project_id, origin, name, arguments).await?
    } else {
        run_inner(app, caller, bound_project_id, origin, name, arguments).await
    };
    outcome
        .map_err(|error| {
            let misused = matches!(error, DispatchError::Parse(_));
            let message = error.localized(locale);
            if misused { attach_schema_context(message, name, locale) } else { message }
        })
}

// Git, `gh`, verificações e varredura de arquivos levam segundos: no runtime assíncrono, segurariam streaming, prazos e
// os outros agentes.
async fn run_on_blocking_thread(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    origin: Option<&ExecutionOrigin>,
    name: &str,
    arguments: Value,
) -> Result<Result<Value, DispatchError>, String> {
    let (worker, caller, origin) = (app.clone(), caller.cloned(), origin.cloned());
    let command = name.to_string();
    let runtime = tokio::runtime::Handle::current();
    tokio::task::spawn_blocking(move || {
        runtime.block_on(run_inner(&worker, caller.as_ref(), bound_project_id, origin.as_ref(), &command, arguments))
    })
    .await
    .map_err(|error| {
        let fields = [("command", name), ("error", &error.to_string())];
        format(locale_from_app(app), "dispatcher.errors.taskFailed", &fields)
    })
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
    let header = format(locale, "dispatcher.errors.expectedSchema", &[("command", name)]);
    format!("{message}\n\n{header}\n{schema}")
}

pub(super) async fn run_inner(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    origin: Option<&ExecutionOrigin>,
    name: &str,
    arguments: Value,
) -> Result<Value, DispatchError> {
    routes::run_command(routes::CommandCall { app, caller, bound_project_id, origin, name, arguments }).await
}
