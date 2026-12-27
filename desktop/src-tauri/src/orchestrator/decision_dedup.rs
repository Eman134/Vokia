use std::collections::{BTreeSet, HashMap};

use crate::events::{DecisionKind, DecisionQuestion};
use crate::mcp::MAX_QUESTIONS_PER_ROUND;
use crate::state::PendingDecision;

// Resultado da validação de uma nova decisão contra as que já estão abertas no mesmo escopo.
pub(super) enum DecisionOpenAction {
    // Já existe decisão aberta equivalente: reaproveita o id sem abrir outra.
    Duplicate(u64),
    // Existia decisão compatível (Pergunta/Escolha) no mesmo escopo: agrupada em `questions`.
    Merged(u64, PendingDecision),
    // Sem conflito: abrir nova decisão normalmente.
    Create(PendingDecision),
}

// Valida a decisão antes de abri-la: deduplica equivalentes e agrupa perguntas/escolhas
// simultâneas no mesmo escopo/agente em uma única rodada (`questions`), evitando múltiplos cartões
// que disparariam execuções concorrentes ao serem respondidos.
pub(super) fn reconcile_open_decision(
    open: &mut HashMap<u64, PendingDecision>,
    incoming: PendingDecision,
) -> DecisionOpenAction {
    let mut matching_ids: Vec<u64> = open
        .iter()
        .filter(|(_, existing)| same_scope(existing, &incoming))
        .map(|(id, _)| *id)
        .collect();
    matching_ids.sort_unstable();

    for &id in &matching_ids {
        if let Some(existing) = open.get(&id) {
            if is_equivalent(existing, &incoming) {
                return DecisionOpenAction::Duplicate(id);
            }
        }
    }

    if is_mergeable(&incoming) {
        for &id in &matching_ids {
            let can_merge = open
                .get(&id)
                .is_some_and(|existing| is_mergeable(existing) && merged_question_count(existing, &incoming) <= MAX_QUESTIONS_PER_ROUND);
            if can_merge {
                if let Some(existing) = open.get_mut(&id) {
                    merge_into_round(existing, incoming);
                    return DecisionOpenAction::Merged(id, existing.clone());
                }
            }
        }
    }

    DecisionOpenAction::Create(incoming)
}

fn same_scope(a: &PendingDecision, b: &PendingDecision) -> bool {
    a.project_id == b.project_id
        && a.agent == b.agent
        && a.room_id == b.room_id
        && a.item_id == b.item_id
        && a.channel_id == b.channel_id
}

fn is_mergeable(decision: &PendingDecision) -> bool {
    matches!(decision.kind, DecisionKind::Pergunta | DecisionKind::Escolha)
}

fn is_equivalent(existing: &PendingDecision, incoming: &PendingDecision) -> bool {
    let compatible_kind = existing.kind == incoming.kind
        || (is_mergeable(existing) && is_mergeable(incoming));
    if !compatible_kind {
        return false;
    }
    // Consentimentos e decisões de fluxo fixo compartilham título e opções genéricos
    // (ex.: "Confirmar ação destrutiva?" / ["Confirmar ação", "Cancelar"]); só são duplicados
    // quando também descrevem exatamente o mesmo detalhe.
    if !is_mergeable(existing) || !is_mergeable(incoming) {
        let same_title = normalize(&existing.title) == normalize(&incoming.title);
        let same_detail = normalize(&existing.detail) == normalize(&incoming.detail);
        return same_title && same_detail;
    }
    let existing_title = normalize(&existing.title);
    let incoming_title = normalize(&incoming.title);
    if !existing_title.is_empty() && existing_title == incoming_title {
        return true;
    }
    if !existing.options.is_empty()
        && !incoming.options.is_empty()
        && normalized_set(&existing.options) == normalized_set(&incoming.options)
    {
        return true;
    }
    let existing_questions = decision_questions(existing);
    let incoming_questions = decision_questions(incoming);
    if !existing_questions.is_empty() && !incoming_questions.is_empty() {
        let existing_titles = normalized_question_titles(&existing_questions);
        let incoming_titles = normalized_question_titles(&incoming_questions);
        if !incoming_titles.is_empty() && incoming_titles.is_subset(&existing_titles) {
            return true;
        }
    }
    false
}

fn merged_question_count(existing: &PendingDecision, incoming: &PendingDecision) -> usize {
    let mut titles = normalized_question_titles(&decision_questions(existing));
    for question in decision_questions(incoming) {
        titles.insert(normalize(&question.title));
    }
    titles.len()
}

fn merge_into_round(existing: &mut PendingDecision, incoming: PendingDecision) {
    let mut questions = decision_questions(existing);
    let mut seen = normalized_question_titles(&questions);
    for question in decision_questions(&incoming) {
        let key = normalize(&question.title);
        if seen.insert(key) {
            questions.push(question);
        }
    }
    existing.kind = DecisionKind::Pergunta;
    existing.options.clear();
    existing.questions = questions;
}

fn decision_questions(decision: &PendingDecision) -> Vec<DecisionQuestion> {
    if !decision.questions.is_empty() {
        return decision.questions.clone();
    }
    vec![DecisionQuestion {
        title: decision.title.clone(),
        options: decision.options.clone(),
        multi: false,
        recommended: None,
    }]
}

fn normalized_question_titles(questions: &[DecisionQuestion]) -> BTreeSet<String> {
    questions
        .iter()
        .map(|question| normalize(&question.title))
        .filter(|title| !title.is_empty())
        .collect()
}

fn normalized_set(items: &[String]) -> BTreeSet<String> {
    items
        .iter()
        .map(|item| normalize(item))
        .filter(|item| !item.is_empty())
        .collect()
}

fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_space = true;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim_end().to_string()
}
