use std::sync::Mutex as StdMutex;

use tauri::Manager;

use crate::agents::Agent;
use crate::mcp::ToolScope;
use crate::orchestration::snapshot::agent_prompt;
use crate::providers::ToolTransport;
use crate::roles::RoleRegistry;

use super::call::AgentCall;
use super::mcp_launch::{McpLaunch, offers_shell, shell_dir};
use super::preload::global_instructions;
use super::settings::{auto_triage_enabled, paused_agents};
use super::step_runner::StepRunner;
use super::super::adapters::{resolve_vokia_cli_path, ProviderAdapter};
use super::super::error::FlowError;
use super::super::fallback::{resolve_program_for, ResolvedCandidate};
use super::super::project_context::project_choices;
use super::super::prompts::{firecrawl_prompt_hint, maestro_role, role_with_options, shell_prompt_hint, ToolPromptMode};
use super::tool_access::tool_scope;

fn tool_mode_for(adapter: &ProviderAdapter, has_mcp: bool) -> ToolPromptMode {
    match adapter.tool_transport() {
        ToolTransport::McpNative if has_mcp => ToolPromptMode::Mcp,
        ToolTransport::VokiaCli if has_mcp && resolve_vokia_cli_path().is_some() => ToolPromptMode::VokiaCli,
        _ => ToolPromptMode::None,
    }
}

impl StepRunner<'_> {
    // `None` quando o candidato não serve ao agente: o Ember só encaminha, então sem ferramentas não fala.
    pub(super) fn build_call(&self, candidate: &ResolvedCandidate) -> Result<Option<AgentCall>, FlowError> {
        let exchange = self.exchange;
        let (app, agent) = (exchange.app, self.agent);
        let adapter = ProviderAdapter::from_cli(crate::i18n::locale_from_app(app), &candidate.cli, &self.providers)?;
        if agent == &Agent::ember() && !adapter.has_tools() {
            return Ok(None);
        }
        let is_ember = agent == &Agent::ember();
        let scope = tool_scope(exchange.orchestration, agent);
        let mcp = if adapter.has_tools() {
            let shell = (!is_ember)
                .then(|| shell_dir(exchange.project.level, exchange.project.dir))
                .flatten();
            McpLaunch::new(
                app,
                self.project_id(),
                agent,
                &crate::orchestration::instances::display_name(exchange.team, agent),
                scope,
                shell,
            )?
        } else {
            None
        };
        let tool_mode = tool_mode_for(&adapter, mcp.is_some());
        let role = self.role(candidate, tool_mode, scope, mcp.as_ref())?;
        let (program, mut user_args) = resolve_program_for(crate::i18n::locale_from_app(app), agent, &candidate.command)?;
        user_args.extend(
            candidate
                .provider
                .resolve_effort_args(&candidate.model, candidate.reasoning_effort.as_deref()),
        );
        super::super::emit::set_agent_channel(app, self.project_id(), agent, exchange.item_id, exchange.channel_id);
        Ok(Some(AgentCall {
            adapter,
            program,
            user_args,
            role,
            model: candidate.model.clone(),
            resume_session: None,
            item_id: exchange.item_id.map(str::to_string),
            channel_id: exchange.channel_id,
            user_request: exchange.user_request.map(str::to_string),
            mcp,
            has_variables: !exchange.definition.variables.is_empty(),
            collected: StdMutex::default(),
        }))
    }

    fn role(
        &self,
        candidate: &ResolvedCandidate,
        tool_mode: ToolPromptMode,
        scope: ToolScope,
        mcp: Option<&McpLaunch>,
    ) -> Result<String, FlowError> {
        let exchange = self.exchange;
        let (app, agent) = (exchange.app, self.agent);
        let prompt = agent_prompt(exchange.orchestration, exchange.team, agent);
        let registered_role = app
            .state::<RoleRegistry>()
            .of_profile(&self.profile)
            .map_err(FlowError::Roles)?;
        let locale = crate::i18n::locale_from_app(app);
        let web_search_configured = super::super::web_search::is_web_search_configured_for_app(app);
        let is_ember = agent == &Agent::ember();
        let global = if is_ember {
            None
        } else {
            global_instructions(app, candidate.provider.protocol, &candidate.provider.id)
        };
        let base = role_with_options(
            self.profile,
            registered_role.as_ref(),
            &prompt.roster,
            prompt.layer.as_ref(),
            exchange.project_context,
            tool_mode,
            scope,
            global.as_deref(),
            candidate.provider.has_native_web_search,
            web_search_configured,
            locale,
        );
        let base = format!(
            "{base}{}{}",
            firecrawl_prompt_hint(tool_mode, locale),
            shell_prompt_hint(tool_mode, offers_shell(mcp), locale),
        );
        if agent != &Agent::ember() {
            return Ok(base);
        }
        let paused = paused_agents(app, self.project_id())?;
        Ok(maestro_role(
            &base,
            &[],
            &project_choices(app)?,
            exchange.orchestration,
            exchange.team,
            &paused,
            tool_mode,
            auto_triage_enabled(app)?,
            locale,
        ))
    }
}
