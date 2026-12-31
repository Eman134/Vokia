use std::sync::atomic::AtomicU32;

use crate::claude::{Access, ClaudeError, Reply};
use crate::permissions::PermissionGate;

use super::call::AgentCall;
use super::super::console::ConsoleSink;

// Contexto novo a cada chamada, mas pela sessão viva: só ela tem canal para o usuário decidir comandos fora da allowlist.
pub(super) async fn fresh_reply(
    access: Access<'_>,
    gate: PermissionGate<'_>,
    pid: &AtomicU32,
    call: &AgentCall,
    message: &str,
    console: &ConsoleSink<'_>,
    runtimes: &super::super::adapters::AdapterRuntimePool,
    inbox: Option<&mut crate::steering::SteerInbox>,
) -> Result<Reply, ClaudeError> {
    call.adapter
        .run_fresh_with_steer(access, gate, pid, call, message, console, runtimes, inbox)
        .await
}

pub(in crate::orchestrator) fn encode_provider_session(
    cli: &str,
    model: &str,
    item_id: Option<&str>,
    session_id: &str,
) -> String {
    format!("{}:{}:{}:{session_id}", cli, model, item_id.unwrap_or(""))
}

pub(in crate::orchestrator) fn decode_provider_session(
    stored: &str,
    cli: &str,
    model: &str,
    item_id: Option<&str>,
) -> Option<String> {
    let prefix = format!("{}:{}:{}:", cli, model, item_id.unwrap_or(""));
    stored
        .strip_prefix(&prefix)
        .map(str::trim)
        .filter(|session_id| !session_id.is_empty())
        .map(str::to_string)
}
