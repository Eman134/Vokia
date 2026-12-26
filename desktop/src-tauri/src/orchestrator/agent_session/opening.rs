use tauri::Manager;

use crate::agents::Agent;
use crate::db::{Db, DbState};
use crate::i18n::{locale_from_app, Locale};

use super::super::prompts::StepPrompts;
use super::super::turns::Exchange;
use super::super::work_steps::{recent_section, HandoffMessage};
use super::handoff::load_handoff_messages;

const CARD_CONVERSATION_MESSAGES: usize = 8;
const CARD_CONVERSATION_CHARS: usize = 4_000;

// Abertura normal de sessão (sem troca de provedor nem rotação): leva o resumo relevante da memória do projeto e a
// conversa já gravada no card, para o agente não depender de procurá-las por iniciativa própria.
pub(super) fn build_opening_prompts(exchange: &Exchange<'_>, agent: &Agent, prompts: &StepPrompts) -> Option<StepPrompts> {
    let db_state = exchange.app.state::<DbState>();
    let db = db_state.db()?;
    let project_id = exchange.key.project_id;
    let query = (!exchange.request.trim().is_empty())
        .then_some(exchange.request)
        .or_else(|| {
            (!exchange.definition.objetivo.trim().is_empty())
                .then_some(exchange.definition.objetivo.as_str())
        });
    let memory = crate::commands::learning::build_compact_memory_context_for_query(
        db,
        project_id,
        exchange.item_id,
        Some(agent.as_str()),
        query,
        exchange.state.economy.memory_context_chars(),
    );
    let conversation = exchange
        .item_id
        .map(|item_id| card_conversation(db, project_id, agent, item_id, &prompts.opening, locale_from_app(exchange.app)))
        .unwrap_or_default();
    let context: Vec<String> = [memory, conversation].into_iter().filter(|section| !section.is_empty()).collect();
    if context.is_empty() {
        return None;
    }
    let context = context.join("\n\n");
    Some(StepPrompts {
        opening: format!("{context}\n\n{}", prompts.opening),
        follow_up: prompts.follow_up.clone(),
        minimal: format!("{context}\n\n{}", prompts.minimal),
    })
}

// O pedido atual e as falas da troca em curso já estão no prompt: só entra o que falta.
pub(super) fn card_conversation(db: &Db, project_id: i64, agent: &Agent, item_id: &str, prompt: &str, locale: Locale) -> String {
    let prompt = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    let missing: Vec<HandoffMessage> = load_handoff_messages(Some(db), project_id, agent, Some(item_id), None)
        .into_iter()
        .filter(|message| !prompt.contains(&message.text))
        .collect();
    let recent = &missing[missing.len().saturating_sub(CARD_CONVERSATION_MESSAGES)..];
    recent_section(locale, recent, CARD_CONVERSATION_CHARS).0
}
