use tauri::{AppHandle, Emitter};

use crate::events::{Agent, AgentState, PermissionOutcome, VokiaEvent, EVENT_NAME};

use super::broker::{emit_agent_state, PermissionBroker};
use super::scope::ExecutionOrigin;

// Quem esperava foi cancelado (o cliente desistiu ou o turno parou): o pedido sai da tela em vez de ficar sem dono.
pub(super) struct AbandonedRequest<'a> {
    pub(super) broker: &'a PermissionBroker,
    pub(super) app: &'a AppHandle,
    pub(super) id: &'a str,
    pub(super) agent: &'a Agent,
    pub(super) origin: &'a ExecutionOrigin,
}

impl Drop for AbandonedRequest<'_> {
    fn drop(&mut self) {
        self.broker.forget(self.id);
        crate::shell::sync_user_attention(self.app, false);
        let _ = self.app.emit(
            EVENT_NAME,
            VokiaEvent::PermissionClosed {
                id: self.id.to_string(),
                project_id: Some(self.origin.project_id),
                outcome: PermissionOutcome::Expired,
            },
        );
        emit_agent_state(self.app, self.agent, AgentState::Idle, self.origin);
    }
}
