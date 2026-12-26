use std::collections::HashSet;
use std::sync::atomic::AtomicU32;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tokio::time::timeout;

use super::response::{contains_captcha_marker, parse_search_response, WebSearchResponse};
use super::texts::{
    auxiliary_system_prompt, auxiliary_timeout_error, auxiliary_user_prompt, captcha_blocked_error,
};
use crate::agents::Agent;
use crate::claude::{self, Access, Reply};
use crate::i18n::Locale;
use crate::orchestrator::adapters::ProviderAdapter;
use crate::orchestrator::console::ConsoleSink;
use crate::orchestrator::error::FlowError;
use crate::orchestrator::fallback::resolve_program_for;
use crate::permissions::{PermissionBroker, PermissionGate};
use crate::providers::{ProviderConfig, ProviderProtocol};
use crate::state::AppState;

const AUX_SEARCH_TIMEOUT_SECS: u64 = 45;
const SEARCH_AGENT_ID: &str = "scout";

// Provedores com busca nativa respondem texto puro: nenhum acesso a arquivos, só a consulta.
struct AuxiliarySearch<'a> {
    app: &'a AppHandle,
    locale: Locale,
    provider: &'a ProviderConfig,
    agent: Agent,
    model: String,
    system_prompt: String,
    user_prompt: String,
}

impl<'a> AuxiliarySearch<'a> {
    fn new(app: &'a AppHandle, locale: Locale, provider: &'a ProviderConfig, query: &str) -> Self {
        let model = if provider.tiers.basic.trim().is_empty() {
            provider.default_model.clone()
        } else {
            provider.tiers.basic.clone()
        };
        Self {
            app,
            locale,
            provider,
            agent: Agent::from_stored(SEARCH_AGENT_ID).unwrap_or_else(Agent::argo),
            model,
            system_prompt: auxiliary_system_prompt(locale),
            user_prompt: auxiliary_user_prompt(locale, query),
        }
    }

    async fn ask_claude_live(&self) -> Result<Reply, String> {
        let (program, _) = resolve_program_for(self.locale, &self.agent, &self.provider.default_command)
            .map_err(|err| err.to_string())?;
        timeout(
            Duration::from_secs(AUX_SEARCH_TIMEOUT_SECS),
            claude::ask(
                &program,
                &self.user_prompt,
                &self.system_prompt,
                &self.model,
            ),
        )
        .await
        .map_err(|_| auxiliary_timeout_error(self.locale))?
        .map_err(|err| err.to_string())
    }

    async fn ask_adapter(&self) -> Result<Reply, String> {
        let state = self.app.state::<AppState>();
        let (program, user_args) = resolve_program_for(self.locale, &self.agent, &self.provider.default_command)
            .map_err(|err| err.to_string())?;
        let adapter = ProviderAdapter::from_config(self.provider.clone());
        let broker = PermissionBroker::default();
        let granted = std::sync::Arc::new(std::sync::Mutex::new(HashSet::new()));
        let gate = PermissionGate {
            app: self.app,
            broker: &broker,
            agent: self.agent.clone(),
            project_id: 0,
            item_id: None,
            room_id: None,
            granted: &granted,
            grant_per_session: false,
        };
        let pid = AtomicU32::new(0);
        let console = ConsoleSink::new(
            self.app,
            crate::session_key::SessionKey {
                project_id: 0,
                agent: self.agent.clone(),
            },
            None,
        );
        let call = crate::orchestrator::agent_session::AgentCall::for_text_ask(
            adapter.clone(),
            program,
            user_args,
            self.system_prompt.clone(),
            self.model.clone(),
        );
        timeout(
            Duration::from_secs(AUX_SEARCH_TIMEOUT_SECS),
            adapter.run_fresh(
                Access::TextOnly,
                gate,
                &pid,
                &call,
                &self.user_prompt,
                &console,
                state.sessions.adapters(),
            ),
        )
        .await
        .map_err(|_| auxiliary_timeout_error(self.locale))?
        .map_err(|err| FlowError::Claude(err).to_string())
    }

    async fn reply(&self) -> Result<Reply, String> {
        match self.provider.protocol {
            ProviderProtocol::ClaudeLive => self.ask_claude_live().await,
            _ => self.ask_adapter().await,
        }
    }
}

pub(super) async fn run_auxiliary_search(
    app: &AppHandle,
    locale: Locale,
    provider: &ProviderConfig,
    query: &str,
    step_label: &str,
) -> Result<WebSearchResponse, String> {
    let reply = AuxiliarySearch::new(app, locale, provider, query)
        .reply()
        .await?;
    if contains_captcha_marker(&reply.text) {
        return Err(captcha_blocked_error(locale));
    }
    Ok(parse_search_response(
        query,
        &reply.text,
        &format!("auxiliary:{}", provider.id),
        step_label,
    ))
}
