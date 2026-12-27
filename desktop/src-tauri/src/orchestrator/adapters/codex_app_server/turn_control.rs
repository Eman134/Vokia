use std::sync::{Arc, PoisonError};

use serde_json::{json, Value as Json};
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::claude::{
    timeout_for, Access, ClaudeError, ConsoleLine, PermissionRequest, PermissionVerdict, Reply,
    TurnActivity,
};
use crate::orchestrator::turn_plan::TurnPlan;
use crate::permissions::PermissionGate;
use crate::providers::ProviderConfig;
use crate::session_key::SessionKey;
use crate::usage::model::ProviderPlanUsage;
use crate::usage::now_millis as usage_now_millis;

use super::super::ConsoleSink;
use super::collector::{CodexTurnCollector, CumulativeTokenCheckpoint, TurnEventCallbacks};
use super::errors::classify_app_server_error;
use super::rpc::{CodexRpcClient, ServerEvent};
use super::sessions::CodexIdleSessions;

async fn recv_codex_steer(rx: &mut Option<&mut mpsc::UnboundedReceiver<String>>) -> String {
    match rx.as_mut() {
        Some(receiver) => match receiver.recv().await {
            Some(message) => message,
            None => {
                *rx = None;
                std::future::pending().await
            }
        },
        None => std::future::pending().await,
    }
}

pub(super) fn permission_request_from_codex(
    id: &Json,
    method: &str,
    params: &Json,
) -> PermissionRequest {
    let req_id = match id {
        Json::String(s) => s.clone(),
        other => other.to_string(),
    };
    let lower = method.to_ascii_lowercase();
    let tool = if lower.contains("filechange") || lower.contains("applypatch") {
        "Edit".to_string()
    } else if lower.contains("command") {
        "Bash".to_string()
    } else {
        method.to_string()
    };
    PermissionRequest {
        id: req_id,
        tool,
        input: params.clone(),
    }
}
impl CodexIdleSessions {
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn drive_turn_loop(
        &self,
        client: &Arc<CodexRpcClient>,
        session_key: &SessionKey,
        thread_id: &str,
        turn_id: Option<&str>,
        events_rx: &mut mpsc::UnboundedReceiver<ServerEvent>,
        mut steer_rx: Option<&mut mpsc::UnboundedReceiver<String>>,
        access: Access<'_>,
        provider: Option<&ProviderConfig>,
        model: &str,
        initial_checkpoint: CumulativeTokenCheckpoint,
        gate: Option<&PermissionGate<'_>>,
        console: Option<&ConsoleSink<'_>>,
    ) -> Result<(Reply, CumulativeTokenCheckpoint, u32), ClaudeError> {
        let mut collector = CodexTurnCollector::new(provider, model, initial_checkpoint);
        let line_timeout = timeout_for(access);

        loop {
            let next_event = tokio::select! {
                biased;
                steer = recv_codex_steer(&mut steer_rx) => {
                    let _ = client
                        .turn_steer(thread_id, turn_id, &steer, self.config.rpc_timeout)
                        .await;
                    continue;
                }
                event = timeout(line_timeout, events_rx.recv()) => {
                    event.map_err(|_| ClaudeError::Timeout(line_timeout))?
                }
            };

            let Some(event) = next_event else {
                return Err(ClaudeError::SessionClosed(client.stderr_snapshot()));
            };

            match event {
                ServerEvent::Notification(msg) => {
                    let mut on_plan = |plan: TurnPlan| {
                        if let Some(sink) = console {
                            sink.turn_plan(plan);
                        }
                    };
                    let mut on_activity = |activity: TurnActivity| {
                        if let Some(sink) = console {
                            sink.live_activity(activity);
                        }
                    };
                    let mut on_rate_limits = |usage: ProviderPlanUsage| {
                        if let Some(sink) = console {
                            sink.provider_usage(usage);
                        }
                    };
                    let mut on_console = |line: ConsoleLine| {
                        if let Some(sink) = console {
                            sink.record(line);
                        }
                    };
                    let mut callbacks = TurnEventCallbacks {
                        on_plan: &mut on_plan,
                        on_activity: &mut on_activity,
                        on_rate_limits: &mut on_rate_limits,
                        on_console: &mut on_console,
                    };
                    collector.process_notification(&msg, usage_now_millis(), &mut callbacks);
                    if let (Some(sink), Some(text)) = (console, collector.take_new_text()) {
                        sink.reply_delta(&text);
                    }
                    if collector.completion.is_some() {
                        break;
                    }
                }
                ServerEvent::ServerRequest { id, method, params } => {
                    self.handle_server_request(client, session_key, id, &method, &params, gate)
                        .await?;
                }
                ServerEvent::Closed(reason) => {
                    return Err(classify_app_server_error(&reason, model, provider));
                }
            }
        }

        let bg_count = collector.active_background_terminals();
        let (reply, checkpoint) = collector.into_reply(thread_id.to_string(), provider)?;
        Ok((reply, checkpoint, bg_count))
    }

    pub(super) async fn handle_server_request(
        &self,
        client: &Arc<CodexRpcClient>,
        session_key: &SessionKey,
        id: Json,
        method: &str,
        params: &Json,
        gate: Option<&PermissionGate<'_>>,
    ) -> Result<(), ClaudeError> {
        let is_question = method.eq_ignore_ascii_case("item/tool/requestUserInput");
        {
            let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(entry) = threads.get_mut(session_key) {
                if is_question {
                    entry.open_questions = entry.open_questions.saturating_add(1);
                } else {
                    entry.pending_approvals = entry.pending_approvals.saturating_add(1);
                }
            }
        }

        let response_result = if is_question {
            json!({ "answers": {} })
        } else if let Some(gate) = gate {
            let req = permission_request_from_codex(&id, method, params);
            let verdict = gate.clone().decide(req).await;
            match verdict {
                PermissionVerdict::Allow => json!({ "decision": "accept" }),
                PermissionVerdict::Deny(_) => json!({ "decision": "decline" }),
            }
        } else {
            json!({ "decision": "decline" })
        };

        {
            let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(entry) = threads.get_mut(session_key) {
                if is_question {
                    entry.open_questions = entry.open_questions.saturating_sub(1);
                } else {
                    entry.pending_approvals = entry.pending_approvals.saturating_sub(1);
                }
            }
        }

        client
            .respond(id, response_result)
            .map_err(|err| ClaudeError::SessionClosed(err.to_string()))
    }

    /// Envia uma correção (steering) diretamente ao turno ativo do Codex sem esperar o fim.
    /// Retorna `Ok(true)` quando entregue ao turno ativo, ou `Ok(false)` se não houver turno ativo.
    pub async fn steer_turn(&self, key: &SessionKey, message: &str) -> Result<bool, ClaudeError> {
        let active = {
            let threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            threads.get(key).and_then(|entry| {
                entry.active_turn_id.as_ref().map(|turn_id| {
                    (
                        entry.server_key.clone(),
                        entry.thread_id.clone(),
                        turn_id.clone(),
                    )
                })
            })
        };
        let Some((server_key, thread_id, turn_id)) = active else {
            return Ok(false);
        };
        let Some(client) = self.existing_server(&server_key).await else {
            return Ok(false);
        };
        client
            .turn_steer(&thread_id, Some(&turn_id), message, self.config.rpc_timeout)
            .await
    }

    pub async fn interrupt_turn(&self, key: &SessionKey) -> Result<bool, ClaudeError> {
        let active = {
            let threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            threads.get(key).and_then(|entry| {
                entry.active_turn_id.as_ref().map(|turn_id| {
                    (
                        entry.server_key.clone(),
                        entry.thread_id.clone(),
                        turn_id.clone(),
                    )
                })
            })
        };
        let Some((server_key, thread_id, turn_id)) = active else {
            return Ok(false);
        };
        let Some(client) = self.existing_server(&server_key).await else {
            return Ok(false);
        };
        client
            .turn_interrupt(&thread_id, Some(&turn_id), self.config.rpc_timeout)
            .await?;
        Ok(true)
    }
}
