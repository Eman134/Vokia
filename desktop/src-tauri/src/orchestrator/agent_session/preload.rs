use std::collections::HashSet;
use std::path::Path;

use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentProfile, Team};
use crate::claude::{Access, LiveSession, ProjectAccess};
use crate::db::OrchestrationSnapshot;
use crate::orchestration::instances::display_name;
use crate::orchestration::snapshot::agent_prompt;
use crate::permissions::ExecutionMode;
use crate::providers::{ProviderProtocol, ProviderRegistry};
use crate::roles::RoleRegistry;
use crate::session_key::SessionKey;
use crate::state::AppState;

use super::mcp_launch::{McpLaunch, offers_shell, ProjectShell};
use super::session_store::{Place, SessionStore};
use super::settings::auto_triage_enabled;
use super::super::error::FlowError;
use super::super::fallback::{
    resolve_candidates, resolve_program_for, LlmTarget, ResolvedCandidate,
};
use super::super::project_context::project_choices;
use super::super::prompts::{
    maestro_role, role_with_options, shell_prompt_hint, ToolPromptMode,
};
use super::tool_access::{coordinators, has_builtin_tools, tool_scope};

pub(in crate::orchestrator) fn preload_targets(
    orchestration: Option<&OrchestrationSnapshot>,
    team: &Team,
    paused: &[Agent],
) -> Vec<Agent> {
    let mut seen = HashSet::new();
    coordinators(orchestration)
        .into_iter()
        .filter(|agent| {
            team.profile(agent).is_some() && !paused.contains(agent) && seen.insert(agent.clone())
        })
        .collect()
}

pub(in crate::orchestrator) fn preload_candidate(
    agent: &Agent,
    profile: &AgentProfile,
    providers: &ProviderRegistry,
    state: &AppState,
    global_active: Option<&LlmTarget>,
    global_fallback: &[LlmTarget],
    execution_mode: ExecutionMode,
) -> Option<ResolvedCandidate> {
    resolve_candidates(
        agent,
        profile,
        providers,
        state,
        global_active,
        global_fallback,
        Some(execution_mode),
    )
    .into_iter()
    .next()
}

pub(in crate::orchestrator) type PreloadedSession = (LiveSession, Option<String>, Place, (String, String));

// Instruções globais são carregadas para todos os provedores e injetadas via role.
pub(in crate::orchestrator) fn global_instructions(
    app: &AppHandle,
    protocol: ProviderProtocol,
    provider_id: &str,
) -> Option<String> {
    let home = match app.path().home_dir() {
        Ok(home) => Some(home),
        Err(err) => {
            crate::diagnostics::log_warn!("Não foi possível localizar a pasta do usuário: {err}");
            None
        }
    };
    super::super::project_instructions::global_instructions(
        home.as_deref(),
        protocol,
        provider_id,
        crate::i18n::locale_from_app(app),
    )
}

#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) fn open_preloaded_session(
    app: &AppHandle,
    project_id: i64,
    project_dir: &Path,
    attachments_dir: &Path,
    execution_mode: ExecutionMode,
    agent: &Agent,
    profile: &AgentProfile,
    team: &Team,
    orchestration: Option<&OrchestrationSnapshot>,
    paused: &[Agent],
    project_context: &str,
    candidate: &ResolvedCandidate,
) -> Result<PreloadedSession, FlowError> {
    let is_ember = agent == &Agent::ember();
    let scope = tool_scope(orchestration, agent);
    let mcp = if candidate.provider.has_tools() {
        McpLaunch::for_agent(
            app,
            ProjectShell { id: project_id, dir: project_dir },
            agent,
            &display_name(team, agent),
            orchestration,
        )?
    } else {
        None
    };
    let tool_mode = if mcp.is_some() {
        ToolPromptMode::Mcp
    } else {
        ToolPromptMode::None
    };
    let prompt = agent_prompt(orchestration, team, agent);
    let registered_role = app
        .state::<RoleRegistry>()
        .of_profile(profile)
        .map_err(FlowError::Roles)?;
    let locale = crate::i18n::locale_from_app(app);
    let web_search_configured = super::super::web_search::is_web_search_configured_for_app(app);
    let global = if is_ember {
        None
    } else {
        global_instructions(app, candidate.provider.protocol, &candidate.provider.id)
    };
    let base = role_with_options(
        profile,
        registered_role.as_ref(),
        &prompt.roster,
        prompt.layer.as_ref(),
        project_context,
        tool_mode,
        scope,
        global.as_deref(),
        candidate.provider.has_native_web_search,
        web_search_configured,
        locale,
    );
    let base = format!("{base}{}", shell_prompt_hint(tool_mode, offers_shell(mcp.as_ref()), locale));
    let role_text = if agent == &Agent::ember() {
        maestro_role(
            &base,
            &[],
            &project_choices(app)?,
            orchestration,
            team,
            paused,
            tool_mode,
            auto_triage_enabled(app)?,
            locale,
        )
    } else {
        base
    };
    let (program, user_args) = resolve_program_for(crate::i18n::locale_from_app(app), agent, &candidate.command)?;
    let store = SessionStore {
        app,
        key: SessionKey {
            project_id,
            agent: agent.clone(),
        },
    };
    let resume = store.load()?;
    let mcp_session = mcp.as_ref().map(McpLaunch::open).transpose()?;
    let access = Access::Project(ProjectAccess {
        dir: project_dir,
        attachments: attachments_dir,
        extra_dirs: &profile.extra_dirs,
        mode: execution_mode,
        builtin_tools: has_builtin_tools(agent),
    });
    let live = LiveSession::open(
        &program,
        &user_args,
        &role_text,
        &candidate.model,
        access,
        resume.as_deref(),
        mcp_session,
    )?;
    let place = Place::for_preload(project_dir.to_path_buf(), execution_mode);
    let provider_key = (candidate.cli.clone(), candidate.model.clone());
    Ok((live, resume, place, provider_key))
}
