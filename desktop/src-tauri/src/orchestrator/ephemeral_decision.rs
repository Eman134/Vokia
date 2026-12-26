use std::sync::atomic::{AtomicU64, Ordering};

use tauri::AppHandle;

use crate::agents::Agent;
use crate::mcp::SlotDecision;
use crate::state::{AppState, PendingDecision};

use super::emit::emit;
use super::error::FlowError;
use super::markers::{parse_decision, ParsedDecision};

const EPHEMERAL_DECISION_ID_BASE: u64 = 900_000_000;

static NEXT_DECISION_ID: AtomicU64 = AtomicU64::new(EPHEMERAL_DECISION_ID_BASE);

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
}
