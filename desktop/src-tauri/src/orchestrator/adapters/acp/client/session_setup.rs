use std::path::Path;

use serde_json::{json, Value as Json};

use crate::claude::ClaudeError;
use crate::orchestrator::work_steps::{build_handoff_packet, HandoffInput};
use crate::providers::ProviderConfig;

use super::session::{ACP_RPC_TIMEOUT, drain_incoming};
use super::super::flavor::AcpFlavor;
use super::super::transport::{AcpTransport, TransportError};

#[allow(clippy::too_many_arguments)]
pub(super) async fn open_or_resume_session(
    transport: &AcpTransport,
    flavor: &dyn AcpFlavor,
    cwd: &Path,
    mcp_servers: &[Json],
    persisted_session_id: Option<&str>,
    provider: Option<&ProviderConfig>,
    model: &str,
    work_steps_blocks: &[String],
) -> Result<(String, bool, Option<String>), ClaudeError> {
    let cwd_str = cwd.to_string_lossy().to_string();

    if let Some(existing_id) = persisted_session_id.map(str::trim).filter(|s| !s.is_empty()) {
        let load_params = json!({
            "sessionId": existing_id,
            "cwd": cwd_str,
            "mcpServers": mcp_servers,
        });
        match transport
            .request("session/load", load_params.clone(), ACP_RPC_TIMEOUT)
            .await
        {
            Ok(res) => {
                drain_incoming(transport);
                let sid = extract_session_id(&res).unwrap_or_else(|| existing_id.to_string());
                return Ok((sid, true, None));
            }
            Err(TransportError::Rpc(rpc)) if rpc.code == -32601 => {
                // `session/load` não suportado: tenta `session/resume`
                match transport
                    .request("session/resume", load_params, ACP_RPC_TIMEOUT)
                    .await
                {
                    Ok(res) => {
                        drain_incoming(transport);
                        let sid = extract_session_id(&res).unwrap_or_else(|| existing_id.to_string());
                        return Ok((sid, true, None));
                    }
                    Err(TransportError::Rpc(resume_rpc))
                        if flavor.is_lost_session_error(resume_rpc.code, &resume_rpc.message) =>
                    {
                        let new_sid = create_new_session(transport, &cwd_str, mcp_servers).await?;
                        let handoff = build_recovery_handoff(
                            provider,
                            model,
                            existing_id,
                            work_steps_blocks,
                        );
                        return Ok((new_sid, false, Some(handoff)));
                    }
                    Err(_) => {
                        let new_sid = create_new_session(transport, &cwd_str, mcp_servers).await?;
                        return Ok((new_sid, false, None));
                    }
                }
            }
            Err(TransportError::Rpc(rpc))
                if flavor.is_lost_session_error(rpc.code, &rpc.message) =>
            {
                let new_sid = create_new_session(transport, &cwd_str, mcp_servers).await?;
                let handoff =
                    build_recovery_handoff(provider, model, existing_id, work_steps_blocks);
                return Ok((new_sid, false, Some(handoff)));
            }
            Err(err) => return Err(ClaudeError::from(err)),
        }
    }

    let new_sid = create_new_session(transport, &cwd_str, mcp_servers).await?;
    Ok((new_sid, false, None))
}

pub(super) async fn create_new_session(
    transport: &AcpTransport,
    cwd: &str,
    mcp_servers: &[Json],
) -> Result<String, ClaudeError> {
    let params = json!({
        "cwd": cwd,
        "mcpServers": mcp_servers,
    });
    let res = transport
        .request("session/new", params, ACP_RPC_TIMEOUT)
        .await
        .map_err(ClaudeError::from)?;
    extract_session_id(&res).ok_or_else(|| {
        ClaudeError::Reported("servidor ACP não retornou sessionId em session/new".to_string())
    })
}

pub(super) async fn set_session_model(
    transport: &AcpTransport,
    session_id: &str,
    model: &str,
) -> Result<(), TransportError> {
    transport
        .request(
            "session/set_model",
            json!({
                "sessionId": session_id,
                "modelId": model,
            }),
            ACP_RPC_TIMEOUT,
        )
        .await
        .map(|_| ())
}

pub(super) fn build_recovery_handoff(
    provider: Option<&ProviderConfig>,
    model: &str,
    lost_session_id: &str,
    work_steps_blocks: &[String],
) -> String {
    let provider_label = provider
        .map(|p| {
            if model.trim().is_empty() {
                p.id.clone()
            } else {
                format!("{} ({model})", p.id)
            }
        })
        .unwrap_or_else(|| model.to_string());

    let packet = build_handoff_packet(&HandoffInput {
        from_provider: Some(provider_label.clone()),
        to_provider: Some(provider_label),
        reason: Some(format!(
            "sessão ACP anterior ({lost_session_id}) perdida ou expirada"
        )),
        objective: None,
        current_request: None,
        card_summary: None,
        open_plan_steps: Vec::new(),
        recent_messages: Vec::new(),
        older_messages: Vec::new(),
        work_steps_blocks: work_steps_blocks.to_vec(),
        history_pointers: Vec::new(),
    });
    packet.text
}

pub(super) fn extract_session_id(val: &Json) -> Option<String> {
    val.get("sessionId")
        .or_else(|| val.get("session_id"))
        .or_else(|| val.get("id"))
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}
