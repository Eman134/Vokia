use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::agents::Agent;
use crate::events::DecisionKind;
use crate::i18n::{self, Locale};
use crate::mcp::SlotDecision;
use crate::state::{AppState, PendingDecision};

use super::emit::emit;
use super::error::FlowError;
use super::fallback::ResolvedCandidate;
use super::markers::{parse_decision, ParsedDecision};

const EPHEMERAL_DECISION_ID_BASE: u64 = 900_000_000;
const DIRECT_FALLBACK_PREFIX: &str = "ephemeral-direct-fallback:";

static NEXT_DECISION_ID: AtomicU64 = AtomicU64::new(EPHEMERAL_DECISION_ID_BASE);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DirectFallbackChoice {
    pub label: String,
    pub cli: String,
    pub model: String,
    pub reasoning_effort: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DirectFallbackPayload {
    cwd_override: Option<String>,
    choices: Vec<DirectFallbackChoice>,
}

pub(crate) struct ResolvedDirectFallback {
    pub choice: DirectFallbackChoice,
    pub cwd_override: Option<String>,
}

pub(crate) fn is_direct_fallback_decision(request: &str) -> bool {
    request.starts_with(DIRECT_FALLBACK_PREFIX)
}

pub(crate) fn parse_direct_fallback_answer(
    request: &str,
    answer: &str,
) -> Option<ResolvedDirectFallback> {
    let raw = request.strip_prefix(DIRECT_FALLBACK_PREFIX)?;
    let payload: DirectFallbackPayload = serde_json::from_str(raw).ok()?;
    let trimmed = answer.trim();
    let choice = payload
        .choices
        .into_iter()
        .find(|c| c.label.eq_ignore_ascii_case(trimmed))?;
    Some(ResolvedDirectFallback {
        choice,
        cwd_override: payload.cwd_override,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn publish_direct_fallback_decision(
    app: &AppHandle,
    state: &AppState,
    locale: Locale,
    agent: &Agent,
    project_id: i64,
    room_id: &str,
    cwd_override: Option<String>,
    failed: &ResolvedCandidate,
    reason: &str,
    alternatives: &[ResolvedCandidate],
) -> Result<u64, FlowError> {
    let choices: Vec<DirectFallbackChoice> = alternatives
        .iter()
        .map(|cand| DirectFallbackChoice {
            label: i18n::format(
                locale,
                "ephemeral.fallbackUseOption",
                &[("provider", &cand.provider.label), ("model", &cand.model)],
            ),
            cli: cand.cli.clone(),
            model: cand.model.clone(),
            reasoning_effort: cand.reasoning_effort.clone(),
        })
        .collect();
    let mut options: Vec<String> = choices.iter().map(|c| c.label.clone()).collect();
    options.push(i18n::text(locale, "ephemeral.fallbackCancel").to_string());
    let payload = DirectFallbackPayload {
        cwd_override,
        choices,
    };
    let request = format!(
        "{DIRECT_FALLBACK_PREFIX}{}",
        serde_json::to_string(&payload).unwrap_or_default()
    );
    let decision = SlotDecision {
        kind: DecisionKind::Escolha,
        title: i18n::text(locale, "ephemeral.fallbackAskTitle").to_string(),
        detail: i18n::format(
            locale,
            "ephemeral.fallbackAskDetail",
            &[
                ("provider", &failed.provider.label),
                ("model", &failed.model),
                ("reason", reason),
            ],
        ),
        options,
        questions: Vec::new(),
    };
    publish_ephemeral_decision(app, state, agent, project_id, room_id, &request, decision)
}

// O agente pode pedir a decisão pela linha #decisao em vez da ferramenta. Linha malformada fica no texto:
// na thread não há novo turno para devolver a recusa ao agente.
pub(super) fn split_marked_decision(reply: String) -> (String, Option<SlotDecision>) {
    match parse_decision(&reply) {
        Some(ParsedDecision { decision: Ok(decision), visible }) => {
            let visible = visible.trim();
            let text = if visible.is_empty() { &decision.title } else { visible }.to_string();
            (text, Some(decision))
        }
        _ => (reply, None),
    }
}

pub(super) fn publish_ephemeral_decision(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    project_id: i64,
    room_id: &str,
    user_text: &str,
    decision: SlotDecision,
) -> Result<u64, FlowError> {
    let id = NEXT_DECISION_ID.fetch_add(1, Ordering::SeqCst);
    let pending = PendingDecision {
        agent: agent.clone(),
        project_id,
        kind: decision.kind,
        title: decision.title,
        detail: decision.detail,
        request: user_text.to_string(),
        item_id: None,
        options: decision.options,
        questions: decision.questions,
        channel_id: None,
        room_id: Some(room_id.to_string()),
    };
    let event = pending.event(id);
    state
        .decisions
        .lock()
        .map_err(|_| FlowError::DecisionsPoisoned)?
        .insert(id, pending);
    emit(app, event)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::split_marked_decision;

    #[test]
    fn linha_decisao_vira_cartao_e_sai_do_texto() {
        let reply = "Escolha abaixo.\n\n#decisao escolha|Moeda|Qual usar?|Real (BRL);Dólar (USD)".to_string();
        let (text, decision) = split_marked_decision(reply);
        assert_eq!(text, "Escolha abaixo.");
        let decision = decision.expect("cartão");
        assert_eq!(decision.title, "Moeda");
        assert_eq!(decision.options, ["Real (BRL)", "Dólar (USD)"]);
    }

    #[test]
    fn so_a_linha_decisao_deixa_o_titulo_como_mensagem() {
        let (text, decision) = split_marked_decision("#decisao escolha|Moeda|Qual usar?|Real;Dólar".to_string());
        assert_eq!(text, "Moeda");
        assert!(decision.is_some());
    }

    #[test]
    fn linha_malformada_continua_visivel() {
        let reply = "#decisao inexistente|Moeda||".to_string();
        let (text, decision) = split_marked_decision(reply.clone());
        assert_eq!(text, reply);
        assert!(decision.is_none());
    }

    #[test]
    fn direct_fallback_decision_parses_choice_and_ignores_cancel() {
        let payload = super::DirectFallbackPayload {
            cwd_override: Some("C:/repo".into()),
            choices: vec![super::DirectFallbackChoice {
                label: "Usar Codex · gpt-5".into(),
                cli: "codex".into(),
                model: "gpt-5".into(),
                reasoning_effort: Some("high".into()),
            }],
        };
        let request = format!(
            "{}{}",
            super::DIRECT_FALLBACK_PREFIX,
            serde_json::to_string(&payload).unwrap()
        );
        assert!(super::is_direct_fallback_decision(&request));
        assert!(super::parse_direct_fallback_answer(&request, "Cancelar").is_none());
        let resolved = super::parse_direct_fallback_answer(&request, "Usar Codex · gpt-5")
            .expect("choice");
        assert_eq!(resolved.choice.cli, "codex");
        assert_eq!(resolved.choice.model, "gpt-5");
        assert_eq!(resolved.choice.reasoning_effort.as_deref(), Some("high"));
        assert_eq!(resolved.cwd_override.as_deref(), Some("C:/repo"));
    }
}
