use crate::claude::ClaudeError;
use crate::mcp::McpSession;
use crate::orchestrator::agent_session::{open_mcp_headless, AgentCall};

pub(super) struct McpSlot<'a> {
    call: &'a AgentCall,
    session: Option<McpSession>,
}

impl<'a> McpSlot<'a> {
    pub(super) fn open(call: &'a AgentCall) -> Result<Self, ClaudeError> {
        let session = open_mcp_headless(call)?;
        if let Some(session) = &session {
            call.begin_mcp_slot(session);
        }
        Ok(Self { call, session })
    }

    pub(super) fn session(&self) -> Option<&McpSession> {
        self.session.as_ref()
    }
}

impl Drop for McpSlot<'_> {
    fn drop(&mut self) {
        if let Some(session) = &self.session {
            self.call.finish_mcp_slot(session);
        }
    }
}
