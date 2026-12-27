use std::path::Path;
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::claude::{isolated_listing_args, Access, ProjectAccess};
use crate::db::DbState;
use crate::i18n::{self, locale_from_app, Locale};
use crate::permissions::ExecutionMode;
use crate::providers::{
    parse_claude_initialize_commands, ProviderCommand, ProviderConfig, ProviderProtocol, ProviderRegistry,
};
use crate::state::AppState;

use super::args::ProviderCommandsArgs;
use super::discovery::{claude_initialize_args, CLAUDE_INIT_REQUEST, CLAUDE_PROVIDER_ID};
use super::process::{resolve_program, BoundedRun};

const CLAUDE_LIST_TIMEOUT: Duration = Duration::from_secs(20);

// Os comandos dependem da pasta: cada projeto pode trazer os próprios.
pub(crate) async fn list_provider_commands_exec(
    app: &AppHandle,
    args: ProviderCommandsArgs,
) -> Result<Vec<ProviderCommand>, String> {
    let locale = locale_from_app(app);
    let provider = app.state::<ProviderRegistry>().get(&args.id).map_err(|error| error.to_string())?;
    if !provider.protocol.runs_commands() {
        return Ok(Vec::new());
    }
    let project_dir = args
        .project_id
        .map(|id| {
            let state = app.state::<DbState>();
            let db = state.require().map_err(|error| error.to_string())?;
            db.project(id).map(|project| project.path).map_err(|error| error.to_string())
        })
        .transpose()?;
    let dir = project_dir.as_deref().map_or_else(|| Access::TextOnly.working_dir(), Path::new);
    list_commands(app, locale, &provider, dir)
        .await
        .map_err(|error| i18n::format(locale, "providers.listCommandsFailed", &[("provider", &provider.label), ("error", &error)]))
}

async fn list_commands(
    app: &AppHandle,
    locale: Locale,
    provider: &ProviderConfig,
    dir: &Path,
) -> Result<Vec<ProviderCommand>, String> {
    if provider.protocol == ProviderProtocol::ClaudeLive {
        return list_claude_commands(locale, &provider.default_command, dir).await;
    }
    let (program, base_args) = resolve_program(locale, &provider.default_command)?;
    let access = Access::Project(ProjectAccess {
        dir,
        attachments: dir,
        extra_dirs: &[],
        mode: ExecutionMode::Planning,
        builtin_tools: true,
    });
    app.state::<AppState>()
        .sessions
        .adapters()
        .list_commands(provider, &program, &base_args, access, locale)
        .await
        .map_err(|error| error.to_string())
}

async fn list_claude_commands(locale: Locale, command: &str, dir: &Path) -> Result<Vec<ProviderCommand>, String> {
    let (program, mut args) = resolve_program(locale, command)?;
    args.extend(claude_initialize_args());
    args.extend(isolated_listing_args());
    let output = BoundedRun::new(locale, CLAUDE_LIST_TIMEOUT)
        .in_dir(dir)
        .run_for_provider(CLAUDE_PROVIDER_ID, &program, &args, Some(CLAUDE_INIT_REQUEST))
        .await?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(parse_claude_initialize_commands)
        .ok_or_else(|| {
            let stderr = String::from_utf8_lossy(&output.stderr);
            i18n::format(locale, "providers.claudeInitializeFailed", &[("error", stderr.trim())])
        })
}
