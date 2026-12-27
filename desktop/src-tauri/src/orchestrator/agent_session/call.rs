use std::path::PathBuf;
use std::sync::Mutex as StdMutex;

use crate::claude::TurnUsage;
use crate::mcp::{
    ExchangeOutcome, McpSession,
};
use crate::providers::CommandInvocation;

use super::mcp_launch::McpLaunch;
use super::super::adapters::{ProviderAdapter, TurnSession};

// Thread aberta direto com o provedor, sem agente do time.
pub(in crate::orchestrator) struct DirectCall {
    pub(in crate::orchestrator) command: Option<CommandInvocation>,
    pub(in crate::orchestrator) has_history: bool,
}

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
    pub(in crate::orchestrator) direct: Option<DirectCall>,
    // Consumo das tentativas que terminaram em erro, para não sumir da contagem.
    pub(in crate::orchestrator) spent: StdMutex<Vec<TurnUsage>>,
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
            direct: None,
            spent: StdMutex::default(),
        }
    }

    pub(in crate::orchestrator) fn turn_session(&self) -> TurnSession<'_> {
        TurnSession {
            resume: self.resume_session.as_deref(),
            keep: self.keeps_session(),
            command: self.direct.as_ref().and_then(|direct| direct.command.as_ref()),
        }
    }

    // O comando vai sozinho na mensagem: a sessão que ele abre não conhece o histórico nem as instruções que iriam no
    // texto, e retomá-la deixaria o próximo turno sem os dois.
    pub(in crate::orchestrator) fn keeps_session(&self) -> bool {
        self.direct.as_ref().is_some_and(|direct| {
            direct.command.is_none()
                || self.resume_session.is_some()
                || (!direct.has_history && self.adapter.sends_role_apart())
        })
    }

    pub(in crate::orchestrator) fn add_spent(&self, usage: Option<TurnUsage>) {
        if let (Some(usage), Ok(mut spent)) = (usage, self.spent.lock()) {
            spent.push(usage);
        }
    }

    pub(in crate::orchestrator) fn take_spent(&self) -> Vec<TurnUsage> {
        self.spent.lock().map(|mut spent| std::mem::take(&mut *spent)).unwrap_or_default()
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
