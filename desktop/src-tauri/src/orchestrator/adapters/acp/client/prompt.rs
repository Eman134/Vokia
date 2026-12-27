use std::time::Duration;

use serde_json::{json, Value as Json};

use crate::claude::{
    classify_provider_error, is_limit_notice_reply, timeout_for, Access, ClaudeError, Reply, ToolStatus, TurnActivity,
    TurnUsage,
};
use crate::mcp::RelaySessionGuard;
use crate::orchestrator::adapters::ConsoleSink;
use crate::permissions::PermissionGate;

use super::super::flavor::build_acp_mcp_servers;
use super::super::transport::{AcpRpcError, TransportError};
use super::incoming::PromptCollector;
use super::prompt_drive::{drive_prompt, PromptChannels};
use super::session::AcpSessionHandle;
use super::session_setup::{
    create_new_session, extract_session_id, set_session_model, RecoveryHandoff,
};
use super::usage::extract_usage_from_result;

const MAX_REMEMBERED_WORK_STEPS: usize = 8;
const SESSION_LIST_TIMEOUT: Duration = Duration::from_secs(5);
const RUNNING_STATUS: &str = "running";

// O que vale para o prompt inteiro: como o agente acessa o projeto, quem aprova e para onde vai o ao vivo.
#[derive(Clone, Copy)]
pub(super) struct PromptContext<'a> {
    pub(super) access: Access<'a>,
    pub(super) gate: Option<&'a PermissionGate<'a>>,
    pub(super) console: Option<&'a ConsoleSink<'a>>,
    pub(super) limit: Duration,
}

pub async fn run_acp_prompt(
    handle: &mut AcpSessionHandle,
    access: Access<'_>,
    message: &str,
    gate: Option<&PermissionGate<'_>>,
    console: Option<&ConsoleSink<'_>>,
) -> Result<Reply, ClaudeError> {
    let ctx = PromptContext {
        access,
        gate,
        console,
        limit: timeout_for(access),
    };
    let mut prompt_text = message.to_string();

    // Se houver steers não lidos devolvidos à fila, anexa-os ao próximo prompt.
    if !handle.unread_steers.is_empty() {
        let steers = std::mem::take(&mut handle.unread_steers);
        prompt_text = format!("{}\n\n{prompt_text}", steers.join("\n"));
    }

    let mut recovered = false;
    loop {
        match execute_single_prompt(handle, &prompt_text, ctx).await {
            Ok(reply) => return Ok(reply),
            Err(PromptFailure::LostSession(rpc)) if !recovered => {
                recovered = true;
                let handoff = recover_session(handle).await?;
                prompt_text = format!(
                    "{handoff}\n\n[Recuperação automática após {}]\n\n{message}",
                    rpc.message
                );
            }
            Err(PromptFailure::LostSession(rpc)) => {
                return Err(ClaudeError::Reported(rpc.to_string()))
            }
            Err(PromptFailure::Error(err)) => return Err(err),
        }
    }
}

// Sessão perdida pelo provedor: abre outra e devolve o repasse do trabalho feito na anterior.
async fn recover_session(handle: &mut AcpSessionHandle) -> Result<String, ClaudeError> {
    let old_sid = handle.session_id.clone();
    let relay_endpoint = handle.relay_guard.as_ref().map(RelaySessionGuard::endpoint);
    let mcp_servers = build_acp_mcp_servers(relay_endpoint.as_ref(), &handle.external_servers);
    let cwd_str = handle.cwd.to_string_lossy().to_string();
    handle.session_id = create_new_session(&handle.transport, &cwd_str, &mcp_servers).await?;
    if !handle.model.trim().is_empty() {
        let _ = set_session_model(&handle.transport, &handle.session_id, &handle.model).await;
    }
    let recovery = RecoveryHandoff {
        provider: handle.provider.as_ref(),
        model: &handle.model,
        work_steps_blocks: &handle.last_work_steps,
        locale: handle.locale,
    };
    Ok(recovery.build(&old_sid))
}

pub(super) enum PromptFailure {
    LostSession(AcpRpcError),
    Error(ClaudeError),
}

pub(super) async fn execute_single_prompt(
    handle: &mut AcpSessionHandle,
    prompt_text: &str,
    ctx: PromptContext<'_>,
) -> Result<Reply, PromptFailure> {
    let params = json!({
        "sessionId": handle.session_id,
        "prompt": [{ "type": "text", "text": prompt_text }]
    });
    let (terminal_tx, terminal_rx) = tokio::sync::mpsc::unbounded_channel();
    let (wait_done_tx, wait_done_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut collector = PromptCollector::new(handle.cwd.clone(), terminal_tx, wait_done_tx);
    let mut channels = PromptChannels {
        terminal_rx,
        wait_done_rx,
    };
    let prompt_result = drive_prompt(handle, &mut collector, &mut channels, params, ctx).await;

    // Drena notificações que chegaram imediatamente antes da resposta final do prompt.
    while let Some(msg) = handle.transport.try_recv_incoming() {
        collector.handle(&handle.transport, msg, ctx).await;
    }
    let result = prompt_result.map_err(|error| prompt_failure(handle, error))?;

    let usage = handle.absorb_usage(&result).or(collector.usage.take()).map(|usage| {
        if handle.flavor.counts_thought_as_output() {
            usage.without_thought_in_output()
        } else {
            usage
        }
    });
    handle
        .track_wake_and_background(&result, &collector.activity)
        .await;
    if let Some(formatted) = collector.work_steps.format(handle.locale) {
        handle.remember_work_steps(formatted.block);
    }
    let text = final_text(&collector.text, &result);
    let only_notice = collector.activity.tools.is_empty()
        && handle
            .provider
            .as_ref()
            .is_some_and(|provider| is_limit_notice_reply(&text, &provider.rate_limit_patterns));
    if only_notice {
        return Err(PromptFailure::Error(ClaudeError::LimitExhausted));
    }
    let mut activity = collector.activity;
    activity.current_step_label = None;
    Ok(Reply {
        text,
        limits: None,
        activity,
        usage,
        session_id: Some(handle.session_id.clone()),
    })
}

fn prompt_failure(handle: &AcpSessionHandle, error: TransportError) -> PromptFailure {
    let TransportError::Rpc(rpc) = error else {
        return PromptFailure::Error(ClaudeError::from(error));
    };
    if handle.flavor.is_lost_session_error(rpc.code, &rpc.message) {
        return PromptFailure::LostSession(rpc);
    }
    let classified = handle.provider.as_ref().and_then(|provider| {
        classify_provider_error(
            &provider.id,
            &handle.model,
            &rpc.message,
            &provider.rate_limit_patterns,
            &provider.model_unavailable_patterns,
        )
    });
    PromptFailure::Error(classified.unwrap_or_else(|| ClaudeError::Reported(rpc.to_string())))
}

fn final_text(streamed: &str, result: &Json) -> String {
    if !streamed.trim().is_empty() {
        return streamed.trim_end().to_string();
    }
    result
        .get("text")
        .or_else(|| result.get("output"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim_end()
        .to_string()
}

impl AcpSessionHandle {
    // Uso e janela de contexto informados pelo provedor alimentam a rotação da sessão.
    fn absorb_usage(&mut self, result: &Json) -> Option<TurnUsage> {
        let usage = extract_usage_from_result(result, self.provider.as_ref(), &self.model);
        if let Some(total) = usage
            .as_ref()
            .and_then(|usage| usage.input_tokens.zip(usage.output_tokens))
            .map(|(input, output)| input + output)
        {
            self.context_tokens_used = self.context_tokens_used.saturating_add(total);
        }
        if let Some(limit_tokens) = result
            .pointer("/usage/contextWindow")
            .or_else(|| result.get("contextWindow"))
            .and_then(Json::as_u64)
        {
            self.context_tokens_limit = Some(limit_tokens);
        }
        usage
    }

    async fn track_wake_and_background(&mut self, result: &Json, activity: &TurnActivity) {
        let has_running_tool = activity
            .tools
            .iter()
            .any(|t| t.status == ToolStatus::Running);
        if self.flavor.wakes_after_prompt_ends() {
            self.wakes_after_prompt_ends = result
                .get("wakesAfterPromptEnds")
                .and_then(Json::as_bool)
                .unwrap_or(false)
                || has_running_tool;
        }
        if self.flavor.checks_background_via_session_list() && has_running_tool {
            self.record_running_sessions().await;
        }
    }

    async fn record_running_sessions(&mut self) {
        let Ok(list) = self
            .transport
            .request("session/list", json!({}), SESSION_LIST_TIMEOUT)
            .await
        else {
            return;
        };
        let Some(sessions) = list.get("sessions").and_then(Json::as_array) else {
            return;
        };
        for session in sessions {
            let status = session.get("status").and_then(Json::as_str).unwrap_or("");
            if !status.eq_ignore_ascii_case(RUNNING_STATUS) {
                continue;
            }
            if let Some(sid) = extract_session_id(session) {
                if !self.unsent_background_turns.contains(&sid) {
                    self.unsent_background_turns.push(sid);
                }
            }
        }
    }

    fn remember_work_steps(&mut self, block: String) {
        self.last_work_steps.push(block);
        if self.last_work_steps.len() > MAX_REMEMBERED_WORK_STEPS {
            self.last_work_steps.remove(0);
        }
    }
}
