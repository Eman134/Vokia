use std::sync::atomic::AtomicU32;

use super::mcp_slot::McpSlot;
use super::provider::ProviderAdapter;
use super::runtime_pool::AdapterRuntimePool;
use super::vokia_cli::VokiaCliTurn;
use super::{antigravity, claude, codex, generic, opencode};
use crate::claude::{Access, ClaudeError, Reply};
use crate::orchestrator::agent_session::AgentCall;
use crate::orchestrator::console::ConsoleSink;
use crate::permissions::PermissionGate;
use crate::providers::ProviderConfig;
use crate::steering::SteerInbox;

struct FreshTurn<'a, 'c> {
    access: Access<'a>,
    gate: PermissionGate<'a>,
    pid: &'a AtomicU32,
    call: &'a AgentCall,
    message: &'a str,
    console: &'a ConsoleSink<'c>,
    runtimes: &'a AdapterRuntimePool,
}

impl FreshTurn<'_, '_> {
    async fn codex_app_server(
        &self,
        provider: &ProviderConfig,
        inbox: Option<&mut SteerInbox>,
    ) -> Result<Reply, ClaudeError> {
        let call = self.call;
        let slot = McpSlot::open(call)?;
        let result = self
            .runtimes
            .codex
            .run_ephemeral_turn_with_steer(
                &call.program,
                &call.user_args,
                &call.role,
                &call.model,
                self.access,
                self.message,
                Some(provider),
                slot.session(),
                Some(&self.gate),
                self.pid,
                Some(self.console),
                call.turn_session(),
                inbox,
            )
            .await;
        drop(slot);
        result
    }

    async fn acp(&self, provider: &ProviderConfig, inbox: Option<&mut SteerInbox>) -> Result<Reply, ClaudeError> {
        let call = self.call;
        let slot = McpSlot::open(call)?;
        let result = self
            .runtimes
            .acp
            .run_ephemeral_turn(
                &call.program,
                &call.user_args,
                &call.role,
                &call.model,
                self.access,
                self.message,
                Some(provider),
                slot.session(),
                Vec::new(),
                Some(&self.gate),
                self.pid,
                Some(self.console),
                call.turn_session(),
                inbox,
            )
            .await;
        drop(slot);
        result
    }

    async fn codex_jsonl(&self, provider: &ProviderConfig) -> Result<Reply, ClaudeError> {
        let call = self.call;
        let slot = McpSlot::open(call)?;
        let result = codex::run_turn(
            &call.program,
            &call.user_args,
            &call.role,
            &call.model,
            self.access,
            self.message,
            self.pid,
            provider,
            slot.session(),
            self.console,
        )
        .await;
        drop(slot);
        result
    }

    async fn opencode(
        &self,
        adapter: &ProviderAdapter,
        provider: &ProviderConfig,
    ) -> Result<Reply, ClaudeError> {
        let call = self.call;
        let vokia_cli = VokiaCliTurn::prepare(adapter.tool_transport(), call)?;
        let result = opencode::run_turn(
            &call.program,
            &call.user_args,
            &call.role,
            &call.model,
            self.access,
            self.message,
            self.pid,
            provider,
            vokia_cli.as_ref(),
            call.resume_session.as_deref(),
            self.console,
        )
        .await;
        vokia_cli.finalize(result, self.access, call)
    }

    async fn antigravity(
        &self,
        adapter: &ProviderAdapter,
        provider: &ProviderConfig,
    ) -> Result<Reply, ClaudeError> {
        let call = self.call;
        let vokia_cli = VokiaCliTurn::prepare(adapter.tool_transport(), call)?;
        let result = antigravity::run_turn(
            &call.program,
            &call.user_args,
            &call.role,
            &call.model,
            self.access,
            self.message,
            self.pid,
            provider,
            vokia_cli.as_ref(),
            call.resume_session.as_deref(),
            self.console,
        )
        .await;
        vokia_cli.finalize(result, self.access, call)
    }

    async fn generic(
        &self,
        adapter: &ProviderAdapter,
        provider: &ProviderConfig,
    ) -> Result<Reply, ClaudeError> {
        let call = self.call;
        let vokia_cli = VokiaCliTurn::prepare(adapter.tool_transport(), call)?;
        let result = generic::run_turn(
            &call.program,
            &call.user_args,
            &call.role,
            &call.model,
            self.access,
            self.message,
            self.pid,
            provider,
            vokia_cli.as_ref(),
            self.console,
        )
        .await;
        vokia_cli.finalize(result, self.access, call)
    }
}

impl ProviderAdapter {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::orchestrator) async fn run_fresh(
        &self,
        access: Access<'_>,
        gate: PermissionGate<'_>,
        pid: &AtomicU32,
        call: &AgentCall,
        message: &str,
        console: &ConsoleSink<'_>,
        runtimes: &AdapterRuntimePool,
    ) -> Result<Reply, ClaudeError> {
        self.run_fresh_with_steer(access, gate, pid, call, message, console, runtimes, None)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::orchestrator) async fn run_fresh_with_steer(
        &self,
        access: Access<'_>,
        gate: PermissionGate<'_>,
        pid: &AtomicU32,
        call: &AgentCall,
        message: &str,
        console: &ConsoleSink<'_>,
        runtimes: &AdapterRuntimePool,
        inbox: Option<&mut SteerInbox>,
    ) -> Result<Reply, ClaudeError> {
        let turn = FreshTurn {
            access,
            gate,
            pid,
            call,
            message,
            console,
            runtimes,
        };
        let provider = self.config();
        let result = match self {
            Self::Claude(_) => {
                claude::run_fresh(access, turn.gate, pid, call, message, console, inbox).await
            }
            Self::CodexAppServer(_) => turn.codex_app_server(provider, inbox).await,
            Self::Acp(_) => turn.acp(provider, inbox).await,
            Self::Codex(_) => turn.codex_jsonl(provider).await,
            Self::OpenCode(_) => turn.opencode(self, provider).await,
            Self::Antigravity(_) => turn.antigravity(self, provider).await,
            Self::Generic(_) => turn.generic(self, provider).await,
        };
        result.map_err(|err| err.with_cli(&provider.id))
    }
}
