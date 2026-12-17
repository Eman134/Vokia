use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::agents::AgentRegistry;
use crate::events::{Agent, DecisionKind};
use crate::i18n::{self, format, locale_from_app, Locale};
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
    let target = target_summary(app, command, &arguments);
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
            questions: Vec::new(),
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

pub(crate) enum ConfirmationOutcome {
    Executed(Value),
    Failed(String),
    Denied,
}

pub(crate) struct AnsweredConfirmation {
    pub command: String,
    pub outcome: ConfirmationOutcome,
}

// Fail-closed: qualquer resposta diferente de COMMAND_CONFIRM_ALLOW descarta sem executar.
pub(crate) async fn apply_answer(
    app: &AppHandle,
    state: &AppState,
    id: u64,
    answer: &str,
) -> Result<Option<AnsweredConfirmation>, FlowError> {
    let entry = {
        let mut pending = state
            .pending_command_confirmations
            .lock()
            .map_err(|_| FlowError::DecisionsPoisoned)?;
        pending.remove(&id)
    };
    let Some(entry) = entry else {
        return Ok(None);
    };
    let outcome = if answer.trim() == COMMAND_CONFIRM_ALLOW {
        let retry_key = (
            entry.project_id,
            entry.command.clone(),
            raw_target_key(&entry.arguments),
        );
        match Box::pin(crate::commands::dispatcher::run_approved(
            app,
            entry.project_id,
            &entry.command,
            entry.arguments,
        ))
        .await
        {
            Ok(result) => ConfirmationOutcome::Executed(result),
            Err(error) => {
                // O usuário já aprovou esta ação: se falhou por validação/erro transitório, permite tentar de novo sem reenviar card.
                if let Ok(mut retries) = state.approved_command_retries.lock() {
                    retries.insert(retry_key);
                }
                ConfirmationOutcome::Failed(error)
            }
        }
    } else {
        ConfirmationOutcome::Denied
    };
    Ok(Some(AnsweredConfirmation {
        command: entry.command,
        outcome,
    }))
}

// O agente recebeu só `awaiting_user_confirmation`: sem este aviso ele nunca sabe o desfecho e o turno morre ali.
pub(crate) fn resume_text(locale: Locale, answered: &AnsweredConfirmation) -> String {
    let command = answered.command.as_str();
    match &answered.outcome {
        ConfirmationOutcome::Executed(result) => format(
            locale,
            "dispatcher.confirmation.executed",
            &[("command", command), ("result", &result.to_string())],
        ),
        ConfirmationOutcome::Failed(error) => format(
            locale,
            "dispatcher.confirmation.failed",
            &[("command", command), ("error", error)],
        ),
        ConfirmationOutcome::Denied => format(
            locale,
            "dispatcher.confirmation.denied",
            &[("command", command)],
        ),
    }
}

const AGENT_TARGET_COMMANDS: &[&str] = &[
    "update_agent",
    "delete_agent",
    "set_agent_instructions",
    "update_builtin_llm",
];

pub(crate) fn consume_approved_retry(
    state: &AppState,
    project_id: i64,
    command: &str,
    arguments: &Value,
) -> bool {
    let key = (project_id, command.to_string(), raw_target_key(arguments));
    state
        .approved_command_retries
        .lock()
        .map(|mut retries| retries.remove(&key))
        .unwrap_or(false)
}

pub(crate) fn grant_approved_retry(
    state: &AppState,
    project_id: i64,
    command: &str,
    arguments: &Value,
) {
    let key = (project_id, command.to_string(), raw_target_key(arguments));
    if let Ok(mut retries) = state.approved_command_retries.lock() {
        retries.insert(key);
    }
}

fn raw_target_key(arguments: &Value) -> Option<String> {
    for key in ["itemId", "id", "agent", "channelId", "scope"] {
        if let Some(value) = arguments.get(key) {
            if let Some(text) = value.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                return Some(text.to_string());
            }
            if let Some(num) = value.as_i64() {
                return Some(num.to_string());
            }
        }
    }
    None
}

fn resolve_agent_display_name(app: &AppHandle, raw_id: &str) -> Option<String> {
    let agent = Agent::from_stored(raw_id)?;
    let registry = app.try_state::<AgentRegistry>()?;
    let team = registry.team().ok()?;
    let name = crate::orchestration::instances::display_name(&team, &agent);
    let trimmed = name.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn target_summary(app: &AppHandle, command: &str, arguments: &Value) -> Option<String> {
    if AGENT_TARGET_COMMANDS.contains(&command) {
        for key in ["id", "agent"] {
            if let Some(raw) = arguments
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if let Some(name) = resolve_agent_display_name(app, raw) {
                    return Some(name);
                }
            }
        }
    }
    if let Some(raw_agent) = arguments
        .get("agent")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(name) = resolve_agent_display_name(app, raw_agent) {
            return Some(name);
        }
    }
    for key in ["itemId", "id", "agent", "channelId", "scope"] {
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
    if let Some(name) = ["draft", "input"]
        .iter()
        .find_map(|key| arguments.get(*key))
        .and_then(|named| named.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        return Some(name.to_string());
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
    let known = [
        "delete_backlog_item",
        "delete_artifact",
        "delete_channel",
        "delete_sprint",
        "clear_conversation",
        "create_agent",
        "update_agent",
        "delete_agent",
        "set_agent_instructions",
        "update_builtin_llm",
        "create_project",
    ];
    if known.contains(&command) {
        let title_key = format!("orchestrator.commandConsent.{command}.title");
        let detail_key = format!("orchestrator.commandConsent.{command}.detail");
        (
            i18n::text(locale, &title_key).to_string(),
            i18n::format(locale, &detail_key, &[("target", &target_suffix)]),
        )
    } else {
        (
            i18n::text(locale, "orchestrator.commandConsent.fallback.title").to_string(),
            i18n::format(
                locale,
                "orchestrator.commandConsent.fallback.detail",
                &[("command", command), ("target", &target_suffix)],
            ),
        )
    }
}
