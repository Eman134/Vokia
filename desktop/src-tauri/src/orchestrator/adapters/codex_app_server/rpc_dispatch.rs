use std::collections::VecDeque;
use std::sync::{Mutex as StdMutex, PoisonError};

use serde_json::Value as Json;

use crate::usage::now_millis as usage_now_millis;
use crate::usage::readers::codex::parse_rate_limits_rpc_message;

use super::errors::RpcError;
use super::rpc::{PendingRequests, ServerEvent, TurnListeners, UsagePushCallback};
use super::rpc_methods::METHOD_RATE_LIMITS_UPDATED;

pub(super) fn dispatch_incoming_message(
    value: Json,
    pending: &StdMutex<PendingRequests>,
    listeners: &StdMutex<TurnListeners>,
    global_usage_push: &StdMutex<Option<UsagePushCallback>>,
) {
    let has_id = value.get("id").is_some_and(|v| !v.is_null());
    let method = value.get("method").and_then(Json::as_str).map(str::to_string);

    match (has_id, method) {
        // Resposta JSON-RPC para uma requisição pendente do cliente.
        (true, None) => {
            let Some(id) = value.get("id").and_then(Json::as_u64) else {
                return;
            };
            let tx = {
                let mut guard = pending.lock().unwrap_or_else(PoisonError::into_inner);
                guard.map.remove(&id)
            };
            if let Some(tx) = tx {
                let outcome = if let Some(err) = value.get("error") {
                    let code = err.get("code").and_then(Json::as_i64).unwrap_or(0);
                    let message = err
                        .get("message")
                        .and_then(Json::as_str)
                        .unwrap_or("erro RPC desconhecido no Codex")
                        .to_string();
                    Err(RpcError { code, message })
                } else {
                    Ok(value.get("result").cloned().unwrap_or(Json::Null))
                };
                let _ = tx.send(outcome);
            }
        }
        // Requisição server -> client (ex.: aprovação de comando ou edição de arquivo).
        (true, Some(method)) => {
            let id = value.get("id").cloned().unwrap_or(Json::Null);
            let params = value.get("params").cloned().unwrap_or(Json::Null);
            let thread_id = extract_notification_thread_id(&params);
            let event = ServerEvent::ServerRequest { id, method, params };
            route_event_to_listener(listeners, thread_id.as_deref(), event);
        }
        // Notificação server -> client.
        (false, Some(method)) => {
            if method == METHOD_RATE_LIMITS_UPDATED {
                if let Ok(Some(usage)) = parse_rate_limits_rpc_message(&value, usage_now_millis()) {
                    let callback = global_usage_push
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    if let Some(cb) = callback {
                        cb(usage);
                    }
                }
            }
            let thread_id = value
                .get("params")
                .and_then(extract_notification_thread_id);
            route_event_to_listener(
                listeners,
                thread_id.as_deref(),
                ServerEvent::Notification(value),
            );
        }
        (false, None) => {}
    }
}

pub(super) fn route_event_to_listener(
    listeners: &StdMutex<TurnListeners>,
    thread_id: Option<&str>,
    event: ServerEvent,
) {
    let guard = listeners.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(tid) = thread_id {
        if let Some(tx) = guard.by_thread.get(tid) {
            let _ = tx.send(event);
            return;
        }
    }
    // Notificações globais (ex.: account/rateLimits/updated sem threadId) vão a todos os turnos ativos.
    if thread_id.is_none() {
        match event {
            ServerEvent::Notification(val) => {
                for tx in guard.by_thread.values() {
                    let _ = tx.send(ServerEvent::Notification(val.clone()));
                }
            }
            ServerEvent::ServerRequest { id, method, params } => {
                if guard.by_thread.len() == 1 {
                    if let Some(tx) = guard.by_thread.values().next() {
                        let _ = tx.send(ServerEvent::ServerRequest { id, method, params });
                    }
                }
            }
            ServerEvent::Closed(reason) => {
                for tx in guard.by_thread.values() {
                    let _ = tx.send(ServerEvent::Closed(reason.clone()));
                }
            }
        }
    }
}

pub(super) fn extract_notification_thread_id(params: &Json) -> Option<String> {
    params
        .get("threadId")
        .or_else(|| params.get("thread_id"))
        .or_else(|| params.pointer("/thread/id"))
        .or_else(|| params.pointer("/turn/threadId"))
        .or_else(|| params.pointer("/turn/thread_id"))
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub(super) fn format_stderr_reason(stderr_tail: &StdMutex<VecDeque<String>>) -> String {
    let guard = stderr_tail.lock().unwrap_or_else(PoisonError::into_inner);
    if guard.is_empty() {
        "o processo codex app-server encerrou inesperadamente.".to_string()
    } else {
        guard.iter().cloned().collect::<Vec<_>>().join("\n")
    }
}

pub(super) fn fail_all_pending(pending: &StdMutex<PendingRequests>, reason: &str) {
    let drained: Vec<_> = {
        let mut guard = pending.lock().unwrap_or_else(PoisonError::into_inner);
        guard.map.drain().collect()
    };
    for (_, tx) in drained {
        let _ = tx.send(Err(RpcError {
            code: 0,
            message: reason.to_string(),
        }));
    }
}

pub(super) fn notify_all_listeners_closed(listeners: &StdMutex<TurnListeners>, reason: &str) {
    let guard = listeners.lock().unwrap_or_else(PoisonError::into_inner);
    for tx in guard.by_thread.values() {
        let _ = tx.send(ServerEvent::Closed(reason.to_string()));
    }
}
