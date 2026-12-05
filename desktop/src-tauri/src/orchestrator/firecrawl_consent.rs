use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::events::{Agent, DecisionKind};
use crate::firecrawl::{self, FirecrawlConsent};
use crate::i18n::{locale_from_app, tr};
use crate::mcp::SlotDecision;
use crate::state::AppState;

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
    tool: &str,
) -> Result<(), FlowError> {
    if has_open_consent(state)? {
        return Ok(());
    }
    let locale = locale_from_app(app);
    open_decision(
        app,
        state,
        agent,
        project_id,
        None,
        &format!("usar o Firecrawl ({tool})"),
        SlotDecision {
            kind: DecisionKind::Consentimento,
            title: tr(locale, "Ativar o Firecrawl?", "Enable Firecrawl?").to_string(),
            detail: tr(
                locale,
                "O agente quer ler páginas da web com o Firecrawl. Sem chave de API e sem o Firecrawl Local rodando, as URLs e buscas vão para a nuvem da Firecrawl (plano gratuito sem cadastro). Ativado, o Firecrawl passa a ser entregue a todos os agentes; mude em Configurações › Pesquisa.",
                "The agent wants to read web pages with Firecrawl. Without an API key or a running Firecrawl Local, URLs and searches go to the Firecrawl cloud (free keyless plan). Once enabled, Firecrawl is given to every agent; change it in Settings › Search.",
            )
            .to_string(),
            options: vec![CONSENT_ALLOW.to_string(), CONSENT_DENY.to_string()],
        },
    )
}

pub fn is_consent_decision(state: &AppState, id: u64) -> Result<bool, FlowError> {
    let decisions = state
        .decisions
        .lock()
        .map_err(|_| FlowError::DecisionsPoisoned)?;
    Ok(decisions
        .get(&id)
        .is_some_and(|decision| decision.kind == DecisionKind::Consentimento))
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
