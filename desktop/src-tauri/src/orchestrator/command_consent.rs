use serde_json::Value;
use tauri::AppHandle;

use crate::events::{Agent, DecisionKind};
use crate::i18n::{format, locale_from_app, tr, Locale};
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
        match Box::pin(crate::commands::dispatcher::run_approved(
            app,
            entry.project_id,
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

fn target_summary(arguments: &Value) -> Option<String> {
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
        "create_agent" => (
            tr(locale, "Criar novo agente?", "Create new agent?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para criar um novo agente no elenco.",
                    "An agent requested to create a new agent in the roster.",
                )
            ),
        ),
        "update_agent" => (
            tr(locale, "Editar agente?", "Update agent?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para alterar a configuração de um agente do elenco.",
                    "An agent requested to update a roster agent's configuration.",
                )
            ),
        ),
        "delete_agent" => (
            tr(locale, "Excluir agente?", "Delete agent?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para excluir este agente do elenco. Os cards dele passam ao Ember.",
                    "An agent requested to delete this agent from the roster. Their cards will move to Ember.",
                )
            ),
        ),
        "set_agent_instructions" => (
            tr(locale, "Alterar instruções do agente?", "Update agent instructions?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para alterar as instruções extras deste agente (a sessão dele será reiniciada).",
                    "An agent requested to change this agent's extra instructions (their session will restart).",
                )
            ),
        ),
        "update_builtin_llm" => (
            tr(locale, "Alterar LLM de agente embutido?", "Update built-in agent LLM?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para alterar o provedor ou modelo de um agente embutido.",
                    "An agent requested to change a built-in agent's provider or model.",
                )
            ),
        ),
        "create_project" => (
            tr(locale, "Criar projeto?", "Create project?").to_string(),
            format!(
                "{}{target_suffix}",
                tr(
                    locale,
                    "Um agente pediu para cadastrar um novo projeto no Vokia.",
                    "An agent requested to register a new project in Vokia.",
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
