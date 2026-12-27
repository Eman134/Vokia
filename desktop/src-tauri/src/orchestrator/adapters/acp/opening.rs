use super::flavor::AcpFlavor;
use crate::mcp::McpSession;

// Primeira mensagem de uma sessão nova: papel do agente, schemas que a CLI não mostra ao modelo e o pedido.
pub(super) fn opening_message(
    role: &str,
    message: &str,
    flavor: &dyn AcpFlavor,
    mcp_session: Option<&McpSession>,
) -> String {
    let schemas = mcp_session
        .filter(|_| flavor.hides_mcp_schemas())
        .and_then(McpSession::frequent_schemas);
    let role = Some(role).filter(|role| !role.trim().is_empty());
    [role, schemas.as_deref(), Some(message)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n\n")
}
