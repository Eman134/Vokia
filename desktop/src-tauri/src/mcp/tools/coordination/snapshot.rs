use super::super::super::registry::Binding;
use super::super::refusal_or_system;
use super::super::to_json;
use super::super::ToolText;
use super::super::SYSTEM_FAILURE;
use super::args::CommandsListArgs;
use crate::agents::AgentRegistry;
use crate::commands::dispatcher::list_commands_for_locale;
use crate::commands::orchestration::read_movements;
use crate::commands::orchestration::read_orchestration;
use crate::db::DbState;
use crate::db::OrchestrationSnapshot;
use tauri::AppHandle;
use tauri::Manager;

pub(in crate::mcp::tools) fn orchestration_snapshot(
    app: &AppHandle,
) -> Result<Option<OrchestrationSnapshot>, String> {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<DbState>();
    let Some(db) = state.db() else {
        return Ok(None);
    };
    db.orchestration()
        .map(Some)
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())
}

pub(in crate::mcp::tools) fn get_orchestration(app: &AppHandle) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    let registry = app.state::<AgentRegistry>();
    let snapshot =
        read_orchestration(db, &registry).map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    to_json(locale, &snapshot)
}

pub(in crate::mcp::tools) fn list_agents(app: &AppHandle) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let listing = app
        .state::<AgentRegistry>()
        .listing_for(
            &app.state::<crate::providers::ProviderRegistry>(),
            crate::i18n::locale_from_app(app),
        )
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    to_json(locale, &listing)
}

pub(in crate::mcp::tools) fn list_movements(app: &AppHandle, binding: &Binding) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    let movements = read_movements(db, binding.project_id)
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    to_json(locale, &movements)
}

pub(in crate::mcp::tools) fn app_commands_list(
    app: &AppHandle,
    binding: &Binding,
    args: CommandsListArgs,
) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let commands: Vec<_> = list_commands_for_locale(args.domain.as_deref(), locale)
        .into_iter()
        .filter(|command| match (command["domain"].as_str(), command["name"].as_str()) {
            (Some(domain), Some(name)) => binding.scope.allows_command(domain, name),
            _ => false,
        })
        .collect();
    to_json(locale, &commands)
}
