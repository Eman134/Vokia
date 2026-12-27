use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::events::{Agent, DecisionKind};
use crate::firecrawl::{self, FirecrawlConsent};
use crate::i18n::{self, locale_from_app};
use crate::mcp::SlotDecision;
use crate::session_key::SessionKey;
use crate::state::{AppState, PendingDecision};

use super::ephemeral_decision::publish_ephemeral_decision;
use super::error::FlowError;
use super::turns::open_decision;

// Espelhados em src/features/decisions/decisionCopy.ts: a interface responde com o texto exato.
pub const CONSENT_ALLOW: &str = "Ativar Firecrawl";
pub const CONSENT_DENY: &str = "Não ativar";

// Uma decisão aberta por vez: agentes que pedem o Firecrawl ao mesmo tempo esperam a mesma resposta.
pub(crate) fn request_consent(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    project_id: i64,
    room_id: Option<&str>,
    tool: &str,
) -> Result<(), FlowError> {
    if has_open_consent(state)? {
        return Ok(());
    }
    let locale = locale_from_app(app);
    let request = format!("usar o Firecrawl ({tool})");
    let decision = SlotDecision {
        kind: DecisionKind::Consentimento,
        title: i18n::text(locale, "orchestrator.firecrawlConsent.title").to_string(),
        detail: i18n::text(locale, "orchestrator.firecrawlConsent.detail").to_string(),
        options: vec![CONSENT_ALLOW.to_string(), CONSENT_DENY.to_string()],
        questions: Vec::new(),
    };
    if let Some(room_id) = room_id {
        return publish_ephemeral_decision(app, state, agent, project_id, room_id, &request, decision).map(|_| ());
    }
    let origin_item = {
        let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
        flow.running.get(&SessionKey { project_id, agent: agent.clone() }).cloned()
    };
    open_decision(app, state, agent, project_id, origin_item.as_deref(), &request, decision)
}

// Na thread, o agente também pode abrir uma decisão de consentimento própria: só a do Firecrawl muda a configuração.
pub(super) fn is_consent(decision: &PendingDecision) -> bool {
    decision.kind == DecisionKind::Consentimento && decision.options.iter().any(|option| option == CONSENT_ALLOW)
}

// Qualquer resposta que não seja a de ativar conta como recusa: na dúvida, nada sai da máquina.
pub(super) fn apply_answer(app: &AppHandle, answer: &str) -> Result<(), FlowError> {
    let db_state = app.state::<DbState>();
    let db = db_state.require()?;
    let mut settings = firecrawl::load_settings(db);
    settings.consent = if answer.trim() == CONSENT_ALLOW {
        FirecrawlConsent::Granted
    } else {
        FirecrawlConsent::Declined
    };
    firecrawl::save_settings(db, &settings)?;
    Ok(())
}

fn has_open_consent(state: &AppState) -> Result<bool, FlowError> {
    let decisions = state
        .decisions
        .lock()
        .map_err(|_| FlowError::DecisionsPoisoned)?;
    Ok(decisions
        .values()
        .any(|decision| decision.kind == DecisionKind::Consentimento))
}
