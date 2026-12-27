use tauri::{AppHandle, Manager};

use crate::agents::{Agent, Team};
use crate::claude::ProjectAccess;
use crate::db::{
    DbState, OrchestrationSnapshot,
};
use crate::permissions::ExecutionOrigin;
use crate::session_key::SessionKey;
use crate::state::AppState;
use crate::task::TaskDefinition;

use super::super::emit::MessageScope;

const MAX_MENTIONED_CARDS: usize = 3;
const MENTIONED_CARD_DESC_MAX_CHARS: usize = 400;

pub(in crate::orchestrator) struct Exchange<'a> {
    pub(in crate::orchestrator) app: &'a AppHandle,
    pub(in crate::orchestrator) state: &'a AppState,
    pub(in crate::orchestrator) project: ProjectAccess<'a>,
    pub(in crate::orchestrator) project_context: &'a str,
    pub(in crate::orchestrator) request: &'a str,
    // O pedido sem a nota do canal, para reenviar sem repeti-la.
    pub(in crate::orchestrator) original_request: &'a str,
    // Só quando o pedido foi digitado pelo usuário; prompts do app e delegações não contam.
    pub(in crate::orchestrator) user_request: Option<&'a str>,
    pub(in crate::orchestrator) item_id: Option<&'a str>,
    pub(in crate::orchestrator) channel_id: Option<i64>,
    pub(in crate::orchestrator) key: SessionKey,
    pub(in crate::orchestrator) definition: &'a TaskDefinition,
    pub(in crate::orchestrator) team: &'a Team,
    pub(in crate::orchestrator) orchestration: Option<&'a OrchestrationSnapshot>,
    pub(in crate::orchestrator) run_id: Option<u64>,
    // Orquestrador a quem a resposta final do fluxo é endereçada quando ninguém mais espera por ela.
    pub(in crate::orchestrator) reply_to: Option<&'a Agent>,
    // Quem pediu ainda precisa do resultado para concluir o próprio trabalho no card.
    pub(in crate::orchestrator) awaits_return: bool,
}

impl<'a> Exchange<'a> {
    pub(in crate::orchestrator) fn scope(&self) -> MessageScope<'a> {
        MessageScope {
            channel_id: self.channel_id,
            item_id: self.item_id,
        }
    }

    // O plano proposto se aprova no próprio card: até lá não há o que cobrar do agente, e um segundo cartão "Aprovar"
    // não aprovaria nada.
    pub(in crate::orchestrator) fn awaits_plan_approval(&self) -> bool {
        self.item_id.is_some_and(|item_id| {
            self.app
                .state::<DbState>()
                .db()
                .is_some_and(|db| db.has_proposed_plan(self.key.project_id, item_id).unwrap_or(false))
        })
    }

    pub(in crate::orchestrator) fn origin(&self) -> ExecutionOrigin {
        ExecutionOrigin {
            project_id: self.key.project_id,
            item_id: self.item_id.map(str::to_string),
            channel_id: self.channel_id,
            room_id: None,
        }
    }

    // O card no prompt poupa ao agente uma ida à API só para chamar read_card; sem banco ou card ilegível,
    // o agente segue podendo chamar read_card. Também resolve menções a tasks no pedido (#ID ou public_id).
    pub(in crate::orchestrator) fn card_context(&self) -> Option<String> {
        let db_state = self.app.state::<DbState>();
        let db = db_state.db()?;
        let mut sections = Vec::new();
        let mut seen_ids = std::collections::HashSet::new();

        if let Some(item_id) = self.item_id {
            if let Ok(text) = crate::mcp::tools::card_text(crate::i18n::locale_from_app(self.app), db, self.key.project_id, item_id) {
                seen_ids.insert(item_id.to_string());
                // Sem a regra, a resposta a uma decisão de triagem virava card novo em vez de continuar este.
                sections.push(format!("{text}\n{}", current_card_rule(item_id)));
            }
        }

        for mentioned_id in extract_mentioned_card_ids(db, self.key.project_id, self.request, &seen_ids)
            .into_iter()
            .take(MAX_MENTIONED_CARDS)
        {
            if let Ok(card) = db.read_card(self.key.project_id, &mentioned_id) {
                seen_ids.insert(mentioned_id);
                sections.push(compact_mentioned_card(&card));
            }
        }

        (!sections.is_empty()).then(|| sections.join("\n\n---\n\n"))
    }

    pub(in crate::orchestrator) fn current_card_pointer(&self) -> Option<String> {
        let item_id = self.item_id?;
        let db_state = self.app.state::<DbState>();
        let card = db_state.db()?.read_card(self.key.project_id, item_id).ok()?;
        let label = format!("{} — {}", card.public_id.as_deref().unwrap_or(&card.id), card.title);
        let locale = crate::i18n::locale_from_app(self.app);
        Some(crate::i18n::format(locale, "prompts.currentCardPointer", &[("card", &label)]))
    }
}

pub(super) fn current_card_rule(item_id: &str) -> String {
    format!(
        "Este pedido continua o card {item_id}: registre o que mudar nele com update_card e save_item_plan; crie outro card só se o pedido pedir outro item."
    )
}

fn compact_mentioned_card(card: &crate::db::BacklogItem) -> String {
    let id_label = card.public_id.as_deref().unwrap_or(&card.id);
    let column = card.column.as_deref().unwrap_or("Backlog");
    let mut out = format!("Card {id_label} ({}): {} [{column}]", card.id, card.title);
    let desc = card.description.as_deref().unwrap_or("").trim();
    if !desc.is_empty() {
        let clipped: String = desc.chars().take(MENTIONED_CARD_DESC_MAX_CHARS).collect();
        let suffix = if desc.chars().count() > MENTIONED_CARD_DESC_MAX_CHARS { "…" } else { "" };
        out.push_str(&format!("\n{clipped}{suffix}"));
    }
    out
}

pub(in crate::orchestrator) fn extract_mentioned_card_ids(
    db: &crate::db::Db,
    project_id: i64,
    text: &str,
    already_seen: &std::collections::HashSet<String>,
) -> Vec<String> {
    let keys = db.active_card_keys(project_id).unwrap_or_default();
    if keys.is_empty() {
        return Vec::new();
    }
    let mut by_key = std::collections::HashMap::<String, String>::new();
    for (id, public_id) in &keys {
        by_key.insert(id.to_ascii_lowercase(), id.clone());
        if let Some(pub_id) = public_id.as_deref() {
            by_key.insert(pub_id.to_ascii_lowercase(), id.clone());
        }
    }

    let mut result = Vec::new();
    let mut local_seen = already_seen.clone();
    for raw_token in text.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_' && c != '#') {
        let trimmed = raw_token.trim_start_matches('#');
        if trimmed.is_empty() {
            continue;
        }
        if let Some(card_id) = by_key.get(&trimmed.to_ascii_lowercase()) {
            if local_seen.insert(card_id.clone()) {
                result.push(card_id.clone());
            }
        }
    }
    result
}
