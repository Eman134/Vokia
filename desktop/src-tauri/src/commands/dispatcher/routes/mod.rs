mod agents;
mod analytics;
mod artifacts;
mod attachments;
mod backlog;
mod channels;
mod inbox;
mod learning;
mod orchestration;
mod permissions;
mod projects;
mod providers;
mod pty;
mod roles;
mod search;
mod settings;
mod tasks;
mod team;
mod transcription;
mod usage;
mod workspace;

use serde_json::Value;
use tauri::AppHandle;

use crate::events::Agent;
use crate::permissions::ExecutionOrigin;

use super::catalog::command_domain;
use super::dispatch::DispatchError;

pub(super) struct CommandCall<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) caller: Option<&'a Agent>,
    pub(super) bound_project_id: Option<i64>,
    // Tela em que o agente conversa; ausente na interface e no comando já aprovado.
    pub(super) origin: Option<&'a ExecutionOrigin>,
    pub(super) name: &'a str,
    pub(super) arguments: Value,
}

// O domínio vem do catálogo `COMMANDS`: comando fora dele não tem rota.
pub(super) async fn run_command(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let Some(domain) = command_domain(call.name) else {
        return Err(DispatchError::UnknownCommand(call.name.to_string()));
    };
    match domain {
        "agents" => agents::run(call).await,
        "analytics" => analytics::run(call).await,
        "artifacts" => artifacts::run(call).await,
        "attachments" => attachments::run(call).await,
        "backlog" => backlog::run(call).await,
        "channels" => channels::run(call).await,
        "inbox" => inbox::run(call).await,
        "learning" => learning::run(call).await,
        "orchestration" => orchestration::run(call).await,
        "permissions" => permissions::run(call).await,
        "projects" => projects::run(call).await,
        "providers" => providers::run(call).await,
        "pty" => pty::run(call).await,
        "roles" => roles::run(call).await,
        "search" => search::run(call).await,
        "settings" => settings::run(call).await,
        "tasks" => tasks::run(call).await,
        "team" => team::run(call).await,
        "transcription" => transcription::run(call).await,
        "usage" => usage::run(call).await,
        "workspace" => workspace::run(call).await,
        _ => Err(DispatchError::UnknownCommand(call.name.to_string())),
    }
}
