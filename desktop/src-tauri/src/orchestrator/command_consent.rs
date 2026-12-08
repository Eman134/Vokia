use serde_json::Value;
use tauri::AppHandle;

use crate::events::{Agent, DecisionKind};
use crate::i18n::{locale_from_app, tr};
use crate::mcp::SlotDecision;
use crate::state::{AppState, PendingCommandConfirmation};

use super::error::FlowError;
use super::turns::open_decision_returning_id;

pub const COMMAND_CONFIRM_ALLOW: &str = "Confirmar ação";
pub const COMMAND_CONFIRM_DENY: &str = "Cancelar";

pub(crate) fn request_confirmation(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    project_id: i64,
    command: &str,
    arguments: Value,
) -> Result<u64, FlowError> {
    {
        let pending = state
            .pending_command_confirmations
            .lock()
            .map_err(|_| FlowError::DecisionsPoisoned)?;
        if let Some((&existing_id, _)) = pending.iter().find(|(_, item)| {
            item.project_id == project_id
                && item.command == command
                && item.arguments == arguments
        }) {
            return Ok(existing_id);
        }
    }

    let locale = locale_from_app(app);
    let target = target_summary(&arguments);
    let (title, detail) = confirmation_copy(locale, command, target.as_deref());
    let decision_id = open_decision_returning_id(
        app,
        state,
        agent,
        project_id,
        arguments.get("itemId").and_then(Value::as_str),
        &format!("confirmar comando destrutivo ({command})"),
        SlotDecision {
            kind: DecisionKind::Consentimento,
            title,
            detail,
            options: vec![
                COMMAND_CONFIRM_ALLOW.to_string(),
                COMMAND_CONFIRM_DENY.to_string(),
            ],
        },
    )?;

    state
        .pending_command_confirmations
        .lock()
        .map_err(|_| FlowError::DecisionsPoisoned)?
        .insert(
            decision_id,
            PendingCommandConfirmation {
                command: command.to_string(),
                arguments,
                project_id,
            },
        );
    Ok(decision_id)
}

pub(crate) fn is_pending(state: &AppState, id: u64) -> Result<bool, FlowError> {
    let pending = state
        .pending_command_confirmations
        .lock()
        .map_err(|_| FlowError::DecisionsPoisoned)?;
    Ok(pending.contains_key(&id))
}

pub(crate) fn discard(state: &AppState, id: u64) {
    if let Ok(mut pending) = state.pending_command_confirmations.lock() {
        pending.remove(&id);
    }
}

// Fail-closed: qualquer resposta diferente de COMMAND_CONFIRM_ALLOW descarta sem executar.
pub(crate) async fn apply_answer(
    app: &AppHandle,
    state: &AppState,
    id: u64,
    answer: &str,
) -> Result<bool, FlowError> {
    let entry = {
        let mut pending = state
            .pending_command_confirmations
            .lock()
            .map_err(|_| FlowError::DecisionsPoisoned)?;
        pending.remove(&id)
    };
    let Some(entry) = entry else {
        return Ok(false);
    };
    if answer.trim() == COMMAND_CONFIRM_ALLOW {
        Box::pin(crate::commands::dispatcher::run_approved(
            app,
            entry.project_id,
            &entry.command,
            entry.arguments,
        ))
        .await
        .map_err(FlowError::CommandConfirmation)?;
    }
    Ok(true)
}

fn target_summary(arguments: &Value) -> Option<String> {
    for key in ["itemId", "id", "channelId", "scope"] {
        if let Some(value) = arguments.get(key) {
            if let Some(text) = value.as_str() {
                if !text.trim().is_empty() {
                    return Some(text.trim().to_string());
                }
            } else if let Some(num) = value.as_i64() {
                return Some(num.to_string());
            }
        }
    }
    None
}

fn confirmation_copy(
    locale: crate::i18n::Locale,
    command: &str,
    target: Option<&str>,
) -> (String, String) {
    let target_suffix = target
        .map(|t| format!(" ({t})"))
        .unwrap_or_default();
    match command {
        "delete_backlog_item" => (
            tr(locale, "Excluir card do backlog?", "Delete backlog card?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para excluir definitivamente este card do backlog. Essa ação é irreversível.",
                    "An agent requested to permanently delete this backlog card. This action cannot be undone.",
                )
            ),
        ),
        "delete_artifact" => (
            tr(locale, "Excluir artefato ou plano?", "Delete artifact or plan?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para excluir definitivamente este artefato (planos também removem suas etapas). Essa ação é irreversível.",
                    "An agent requested to permanently delete this artifact (plans also remove their stages). This action cannot be undone.",
                )
            ),
        ),
        "delete_channel" => (
            tr(locale, "Excluir canal do projeto?", "Delete project channel?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para excluir este canal do projeto.",
                    "An agent requested to delete this project channel.",
                )
            ),
        ),
        "delete_sprint" => (
            tr(locale, "Excluir sprint do projeto?", "Delete project sprint?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para excluir esta sprint e desvincular seus cards.",
                    "An agent requested to delete this sprint and unlink its cards.",
                )
            ),
        ),
        "clear_conversation" => (
            tr(locale, "Apagar conversa do projeto?", "Clear project conversation?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para apagar o histórico de conversa do projeto. Essa ação é irreversível.",
                    "An agent requested to clear the project's conversation history. This action cannot be undone.",
                )
            ),
        ),
        _ => (
            tr(locale, "Confirmar ação destrutiva?", "Confirm destructive action?").to_string(),
            format!(
                "{} `{command}`{target_suffix}.",
                tr(
                    locale,
                    "Um agente solicitou a execução da ação destrutiva",
                    "An agent requested execution of the destructive action",
                )
            ),
        ),
    }
}
