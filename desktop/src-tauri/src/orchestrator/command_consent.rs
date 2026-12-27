use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::agents::AgentRegistry;
use crate::db::DbState;
use crate::events::{Agent, DecisionKind};
use crate::i18n::{self, format, locale_from_app, Locale};
use crate::mcp::SlotDecision;
use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::state::{AppState, PendingCommandConfirmation};

use super::ephemeral_decision::publish_ephemeral_decision;
use super::error::FlowError;
use super::turns::open_decision_returning_id;

pub const COMMAND_CONFIRM_ALLOW: &str = "Confirmar ação";
pub const COMMAND_CONFIRM_DENY: &str = "Cancelar";

const CONFIRMATION_REQUEST_PREFIX: &str = "confirmar comando destrutivo (";

pub(crate) fn is_confirmation_request(request: &str) -> bool {
    request.starts_with(CONFIRMATION_REQUEST_PREFIX)
}

// Comandos globais destrutivos ou de controle de segurança nunca podem pular confirmação, nem em Bypass.
const NEVER_BYPASS_COMMANDS: [&str; 5] = [
    "erase_all_data",
    "delete_project",
    "set_setting",
    "answer_permission",
    "answer_decision",
];

// None quando o agente pode executar já: tela em Bypass (exceto never-bypass) ou ação aprovada nesta sessão.
pub(crate) fn pending_confirmation(
    app: &AppHandle,
    agent: &Agent,
    origin: &ExecutionOrigin,
    command: &str,
    arguments: &Value,
) -> Option<Result<Value, String>> {
    let state = app.state::<AppState>();
    let never_bypass = NEVER_BYPASS_COMMANDS.contains(&command);
    if !never_bypass
        && (state.permissions.mode(app, origin) == ExecutionMode::Bypass
            || has_session_approval(&state, origin.project_id, command, arguments))
    {
        return None;
    }
    let outcome = request_confirmation(app, &state, agent, origin, command, arguments.clone())
        .map(|decision_id| {
            json!({
                "status": "awaiting_user_confirmation",
                "decisionId": decision_id,
                "command": command,
                "message": i18n::text(locale_from_app(app), "dispatcher.errors.confirmPending"),
            })
        })
        .map_err(|error| error.to_string());
    Some(outcome)
}

fn request_confirmation(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    origin: &ExecutionOrigin,
    command: &str,
    arguments: Value,
) -> Result<u64, FlowError> {
    let project_id = origin.project_id;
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
    let target = target_summary(app, project_id, command, &arguments);
    let (title, detail) = confirmation_copy(locale, command, target.as_deref());
    let request = format!("{CONFIRMATION_REQUEST_PREFIX}{command})");
    let decision = SlotDecision {
        kind: DecisionKind::Consentimento,
        title,
        detail,
        options: vec![
            COMMAND_CONFIRM_ALLOW.to_string(),
            COMMAND_CONFIRM_DENY.to_string(),
        ],
        questions: Vec::new(),
    };
    let decision_id = match origin.room_id.as_deref() {
        Some(room_id) => publish_ephemeral_decision(app, state, agent, project_id, room_id, &request, decision)?,
        None => {
            open_decision_returning_id(app, state, agent, project_id, origin.item_id.as_deref(), &request, decision)?
        }
    };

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
                agent: agent.clone(),
                origin: origin.clone(),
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

pub(crate) fn requester(state: &AppState, id: u64) -> Result<Option<(Agent, ExecutionOrigin)>, FlowError> {
    let pending = state
        .pending_command_confirmations
        .lock()
        .map_err(|_| FlowError::DecisionsPoisoned)?;
    Ok(pending.get(&id).map(|entry| (entry.agent.clone(), entry.origin.clone())))
}

pub(crate) fn has_pending_from(state: &AppState, (agent, origin): &(Agent, ExecutionOrigin)) -> Result<bool, FlowError> {
    let pending = state
        .pending_command_confirmations
        .lock()
        .map_err(|_| FlowError::DecisionsPoisoned)?;
    Ok(pending.values().any(|entry| entry.agent == *agent && entry.origin == *origin))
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
        // Salva o consentimento para a sessão (exceto comandos never-bypass, que sempre pedem confirmação).
        if !NEVER_BYPASS_COMMANDS.contains(&entry.command.as_str()) {
            grant_session_approval(state, entry.project_id, &entry.command, &entry.arguments);
        }
        match Box::pin(crate::commands::dispatcher::run_approved(
            app,
            &entry.agent,
            entry.project_id,
            &entry.origin,
            &entry.command,
            entry.arguments,
        ))
        .await
        {
            Ok(result) => ConfirmationOutcome::Executed(result),
            Err(error) => ConfirmationOutcome::Failed(error),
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

pub(crate) fn has_session_approval(
    state: &AppState,
    project_id: i64,
    command: &str,
    arguments: &Value,
) -> bool {
    let key = (project_id, command.to_string(), raw_target_key(arguments));
    state
        .approved_command_retries
        .lock()
        .map(|retries| retries.contains(&key))
        .unwrap_or(false)
}

pub(crate) fn grant_session_approval(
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

fn value_as_target_string(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str().map(str::trim).filter(|s| !s.is_empty()) {
        return Some(text.to_string());
    }
    if let Some(num) = value.as_i64() {
        return Some(num.to_string());
    }
    None
}

fn extract_target_value(arguments: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(found) = arguments.get(*key).and_then(value_as_target_string) {
            return Some(found);
        }
    }
    for container in ["input", "draft"] {
        let Some(nested) = arguments.get(container) else {
            continue;
        };
        for key in keys {
            if let Some(found) = nested.get(*key).and_then(value_as_target_string) {
                return Some(found);
            }
        }
    }
    None
}

fn extract_origin_target(arguments: &Value) -> Option<String> {
    let origin = arguments
        .get("input")
        .or_else(|| arguments.get("draft"))
        .and_then(|v| v.get("origin"))
        .or_else(|| arguments.get("origin"))?;
    origin
        .get("path")
        .or_else(|| origin.get("repo"))
        .and_then(value_as_target_string)
}

// O caminho entra na chave: aprovar um destino não aprova os outros.
fn raw_target_key(arguments: &Value) -> Option<String> {
    let path = extract_target_value(arguments, &["path", "dir"]);
    match (record_key(arguments), path) {
        (Some(record), Some(path)) => Some(format!("{record} → {path}")),
        (record, path) => record.or(path),
    }
}

fn record_key(arguments: &Value) -> Option<String> {
    extract_target_value(arguments, &["itemId", "id", "agent", "channelId", "scope"]).or_else(|| {
        let name = extract_target_value(arguments, &["name"]);
        let origin = extract_origin_target(arguments);
        match (name, origin) {
            (Some(n), Some(o)) => Some(format!("{n}:{o}")),
            (Some(n), None) => Some(n),
            (None, Some(o)) => Some(o),
            (None, None) => None,
        }
    })
}

fn resolve_agent_display_name(app: &AppHandle, raw_id: &str) -> Option<String> {
    let agent = Agent::from_stored(raw_id)?;
    let registry = app.try_state::<AgentRegistry>()?;
    let team = registry.team().ok()?;
    let name = crate::orchestration::instances::display_name(&team, &agent);
    let trimmed = name.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn target_summary(app: &AppHandle, project_id: i64, command: &str, arguments: &Value) -> Option<String> {
    if AGENT_TARGET_COMMANDS.contains(&command) {
        if let Some(raw) = extract_target_value(arguments, &["id", "agent"]) {
            if let Some(name) = resolve_agent_display_name(app, &raw) {
                return Some(name);
            }
        }
    }
    if let Some(raw_agent) = extract_target_value(arguments, &["agent"]) {
        if let Some(name) = resolve_agent_display_name(app, &raw_agent) {
            return Some(name);
        }
    }
    let key = raw_target_key(arguments)?;
    Some(card_title(app, project_id, arguments).map_or_else(|| key.clone(), |title| format!("{key} · {title}")))
}

fn card_title(app: &AppHandle, project_id: i64, arguments: &Value) -> Option<String> {
    let item_id = arguments.get("itemId").and_then(Value::as_str)?;
    let db_state = app.state::<DbState>();
    let card = db_state.require().ok()?.read_card(project_id, item_id).ok()?;
    Some(card.title)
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
        "open_card_pr",
        "prototype_export",
        "prototype_export_zip",
        "prototype_import_zip",
        "prototype_put_asset",
        "configure_connector",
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

#[cfg(test)]
#[path = "../../tests/command_consent_tests.rs"]
mod tests;
