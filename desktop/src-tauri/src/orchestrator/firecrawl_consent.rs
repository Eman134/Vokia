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
            title: tr(locale, "Usar a nuvem da Firecrawl?", "Use the Firecrawl cloud?").to_string(),
            detail: tr(
                locale,
                "O agente precisa da nuvem da Firecrawl: para buscar na web, rastrear sites ou ler o que o Vokia não lê sozinho (página que exige JavaScript, site que bloqueia robôs, PDF escaneado). Buscas, URLs e esses arquivos vão para os servidores da Firecrawl (plano gratuito sem cadastro se não houver chave). Páginas e documentos comuns continuam sendo lidos no próprio Vokia. Ativada, a Firecrawl passa a ser entregue a todos os agentes; mude em Configurações › Pesquisa.",
                "The agent needs the Firecrawl cloud: to search the web, crawl sites or read what Vokia cannot read on its own (pages that need JavaScript, sites that block bots, scanned PDFs). Searches, URLs and those files go to Firecrawl servers (free keyless plan when there is no key). Regular pages and documents are still read inside Vokia. Once enabled, Firecrawl is given to every agent; change it in Settings › Search.",
            )
            .to_string(),
            options: vec![CONSENT_ALLOW.to_string(), CONSENT_DENY.to_string()],
            questions: Vec::new(),
        },
    )
}

#[allow(dead_code)]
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
