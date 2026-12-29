use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::events::Agent;
use crate::i18n::{locale_from_app, text};
use crate::orchestrator::command_consent;
use crate::permissions::{is_outside_project, ExecutionMode, ExecutionOrigin, PLANNING_DENIAL};
use crate::state::AppState;

use super::policy::{CommandMeta, CommandPolicy};

// Argumentos que são caminho no disco: apontar para fora do projeto passa pelo usuário.
const FILE_ARGUMENTS: &[(&str, &str)] = &[
    ("inspect_folder", "path"),
    ("prototype_export", "dir"),
    ("prototype_export_zip", "path"),
    ("prototype_import_zip", "path"),
    ("prototype_put_asset", "path"),
];

// Comandos ConfirmByUser que alteram disco/git/conectores/terminais e não podem rodar em modo Planning.
const PLANNING_BLOCKED_COMMANDS: [&str; 8] = [
    "delete_workspace_file",
    "git_checkout_branch",
    "configure_connector",
    "restore_turn_checkpoint",
    "restore_checkpoint",
    "open_card_pr",
    "pty_spawn",
    "pty_write",
];

// None quando o agente pode seguir; Some traz a recusa ou o aviso de que a confirmação foi pedida.
pub(super) fn blocked(
    app: &AppHandle,
    agent: &Agent,
    origin: &ExecutionOrigin,
    command: &CommandMeta,
    arguments: &Value,
) -> Option<Result<Value, String>> {
    let guarded = command.policy == CommandPolicy::GuardedWrite;
    let mode = app.state::<AppState>().permissions.mode(app, origin);
    if mode == ExecutionMode::Planning
        && (guarded || PLANNING_BLOCKED_COMMANDS.contains(&command.name))
    {
        return Some(Err(text(locale_from_app(app), PLANNING_DENIAL).to_string()));
    }
    let needs_user = command.policy == CommandPolicy::ConfirmByUser
        || (guarded && mode == ExecutionMode::Manual)
        || leaves_project(app, origin.project_id, command.name, arguments);
    if !needs_user {
        return None;
    }
    command_consent::pending_confirmation(app, agent, origin, command.name, arguments)
}

fn leaves_project(app: &AppHandle, project_id: i64, command: &str, arguments: &Value) -> bool {
    FILE_ARGUMENTS
        .iter()
        .filter(|(name, _)| *name == command)
        .filter_map(|(_, field)| arguments.get(*field).and_then(Value::as_str))
        .any(|path| is_outside_project(app, project_id, path))
}
