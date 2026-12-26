use std::path::PathBuf;
use std::sync::Mutex as StdMutex;

use crate::mcp::{
    ExchangeOutcome, McpSession,
};

use super::mcp_launch::McpLaunch;
use super::super::adapters::ProviderAdapter;

pub(in crate::orchestrator) struct AgentCall {
    pub(in crate::orchestrator) adapter: ProviderAdapter,
    pub(in crate::orchestrator) program: PathBuf,
    pub(in crate::orchestrator) user_args: Vec<String>,
    pub(in crate::orchestrator) role: String,
    pub(in crate::orchestrator) model: String,
    pub(in crate::orchestrator) resume_session: Option<String>,
    pub(in crate::orchestrator) item_id: Option<String>,
    pub(in crate::orchestrator) channel_id: Option<i64>,
    pub(in crate::orchestrator) user_request: Option<String>,
    pub(in crate::orchestrator) mcp: Option<McpLaunch>,
    pub(in crate::orchestrator) has_variables: bool,
    pub(in crate::orchestrator) collected: StdMutex<ExchangeOutcome>,
}

impl AgentCall {
    pub(in crate::orchestrator) fn for_text_ask(
        adapter: ProviderAdapter,
        program: PathBuf,
        user_args: Vec<String>,
        role: String,
        model: String,
    ) -> Self {
        Self {
            adapter,
            program,
            user_args,
            role,
            model,
            resume_session: None,
            item_id: None,
            channel_id: None,
            user_request: None,
            mcp: None,
            has_variables: false,
            collected: StdMutex::default(),
        }
    }

    pub(in crate::orchestrator) fn item_id(&self) -> Option<&str> {
        self.item_id.as_deref()
    }

    pub(in crate::orchestrator) fn has_mcp(&self) -> bool {
        self.mcp.is_some()
    }

    pub(in crate::orchestrator) fn has_collected_actions(&self) -> bool {
        self.collected.lock().is_ok_and(|outcome| {
            !outcome.confirmations.is_empty()
                || outcome.decision.is_some()
                || outcome.proposal.is_some()
                || !outcome.delegations.is_empty()
                || !outcome.variables.accepted.is_empty()
        })
    }

    pub(in crate::orchestrator) fn begin_mcp_slot(&self, session: &McpSession) {
        let slot = session.slot();
        slot.begin(self.item_id.as_deref(), self.channel_id, self.user_request.as_deref());
        if self.has_variables {
            slot.enable_variables();
        }
    }

    pub(in crate::orchestrator) fn finish_mcp_slot(&self, session: &McpSession) {
        let outcome = session.slot().end();
        if let Ok(mut collected) = self.collected.lock() {
            *collected = outcome;
        }
    }
}
