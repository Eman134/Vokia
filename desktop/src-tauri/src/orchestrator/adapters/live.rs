use super::mcp_slot::McpSlot;
use super::provider::ProviderAdapter;
use super::runtime_pool::AdapterRuntimePool;
use crate::claude::{Access, ClaudeError, Reply};
use crate::orchestrator::agent_session::{
    decode_provider_session, encode_provider_session, AgentCall, AgentSession, SessionStore,
};
use crate::orchestrator::console::ConsoleSink;
use crate::steering::SteerInbox;
use crate::orchestrator::error::FlowError;
use crate::orchestrator::prompts::StepPrompts;
use crate::permissions::PermissionGate;
use crate::providers::ProviderConfig;

fn persisted_session(
    store: &SessionStore<'_>,
    provider: &ProviderConfig,
    call: &AgentCall,
) -> Option<String> {
    let stored = store.load().ok().flatten()?;
    decode_provider_session(&stored, &provider.id, &call.model, call.item_id())
}

fn remember_session(
    held: &mut AgentSession,
    store: &SessionStore<'_>,
    provider: &ProviderConfig,
    call: &AgentCall,
    reply: &Reply,
) -> Result<(), FlowError> {
    if let Some(session_id) = reply.session_id.as_deref() {
        store.save(&encode_provider_session(
            &provider.id,
            &call.model,
            call.item_id(),
            session_id,
        ))?;
    }
    held.provider_key = Some((provider.id.clone(), call.model.clone()));
    Ok(())
}

fn tagged(provider: &ProviderConfig, err: ClaudeError) -> FlowError {
    FlowError::Claude(err.with_cli(&provider.id))
}

impl ProviderAdapter {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::orchestrator) async fn run_live(
        &self,
        held: &mut AgentSession,
        access: Access<'_>,
        gate: PermissionGate<'_>,
        store: &SessionStore<'_>,
        call: &AgentCall,
        prompts: &StepPrompts,
        first: bool,
        console: &ConsoleSink<'_>,
        runtimes: &AdapterRuntimePool,
        inbox: Option<&mut SteerInbox>,
    ) -> Result<Option<Reply>, FlowError> {
        match (self, access) {
            (Self::Claude(provider), Access::Project(project)) => held
                .reply(project, gate, store, call, prompts, first, console, inbox)
                .await
                .map_err(|err| match err {
                    FlowError::Claude(err) => FlowError::Claude(err.with_cli(&provider.id)),
                    other => other,
                }),
            (Self::CodexAppServer(provider), _) => {
                let args = LiveTurnArgs {
                    held,
                    access,
                    gate,
                    store,
                    call,
                    prompts,
                    console,
                    runtimes,
                    inbox,
                };
                args.run_codex(provider).await.map(Some)
            }
            (Self::Acp(provider), _) => {
                let args = LiveTurnArgs {
                    held,
                    access,
                    gate,
                    store,
                    call,
                    prompts,
                    console,
                    runtimes,
                    inbox,
                };
                args.run_acp(provider).await.map(Some)
            }
            _ => Ok(None),
        }
    }
}

struct LiveTurnArgs<'a, 'c> {
    held: &'a mut AgentSession,
    access: Access<'a>,
    gate: PermissionGate<'a>,
    store: &'a SessionStore<'a>,
    call: &'a AgentCall,
    prompts: &'a StepPrompts,
    console: &'a ConsoleSink<'c>,
    runtimes: &'a AdapterRuntimePool,
    inbox: Option<&'a mut SteerInbox>,
}

impl LiveTurnArgs<'_, '_> {
    async fn run_codex(self, provider: &ProviderConfig) -> Result<Reply, FlowError> {
        let call = self.call;
        let persisted = persisted_session(self.store, provider, call);
        let slot = McpSlot::open(call).map_err(|err| tagged(provider, err))?;
        let result = self
            .runtimes
            .codex
            .run_persistent_turn(
                self.console.session_key().clone(),
                call.item_id().map(str::to_string),
                &call.program,
                &call.user_args,
                &call.role,
                &call.model,
                self.access,
                &self.prompts.opening,
                &self.prompts.follow_up,
                persisted.as_deref(),
                Some(provider),
                slot.session(),
                Some(&self.gate),
                &self.held.pid,
                Some(self.console),
                self.inbox,
            )
            .await;
        drop(slot);
        let reply = result.map_err(|err| tagged(provider, err))?;
        remember_session(self.held, self.store, provider, call, &reply)?;
        Ok(reply)
    }

    async fn run_acp(self, provider: &ProviderConfig) -> Result<Reply, FlowError> {
        let call = self.call;
        let persisted = persisted_session(self.store, provider, call);
        let slot = McpSlot::open(call).map_err(|err| tagged(provider, err))?;
        let result = self
            .runtimes
            .acp
            .run_persistent_turn(
                self.console.session_key().clone(),
                call.item_id().map(str::to_string),
                &call.program,
                &call.user_args,
                &call.role,
                &call.model,
                self.access,
                &self.prompts.opening,
                &self.prompts.follow_up,
                persisted.as_deref(),
                Some(provider),
                slot.session(),
                Vec::new(),
                Some(&self.gate),
                &self.held.pid,
                Some(self.console),
                self.inbox,
            )
            .await;
        drop(slot);
        let reply = result.map_err(|err| tagged(provider, err))?;
        remember_session(self.held, self.store, provider, call, &reply)?;
        Ok(reply)
    }
}
