use crate::events::{DecisionKind, DecisionQuestion};
use crate::i18n::{self, Locale};
use crate::mcp::{SlotDecision, MAX_QUESTIONS_PER_ROUND};

use super::super::continuation::{is_approval_wait, plain_line, reply_questions};
use super::super::web_search::truncate_chars;
use super::gates::has_pending_decision_for;
use super::turn_loop::TurnLoop;

const TITLE_MAX_CHARS: usize = 90;
const QUESTION_MAX_CHARS: usize = 220;
const DETAIL_MAX_CHARS: usize = 400;
// A partir daqui a resposta deveria ter aberto uma rodada de perguntas em vez de perguntar no texto.
const QUESTIONS_FOR_ROUND: usize = 2;

impl TurnLoop<'_, '_> {
    // Várias perguntas ao usuário no texto, sem decisão aberta: o agente refaz uma vez com request_decision e
    // questions. Resposta que volta a um agente que espera por ela não conta. Só uma vez por troca; se insistir, o fim
    // da cadeia monta a decisão curta sozinho.
    pub(super) fn question_round_refusal(&mut self, visible: &str, with_tools: bool, delegated: bool) -> Option<String> {
        let asks = with_tools
            && !delegated
            && self.turn.requesters.is_empty()
            && !self.question_round_asked
            && !crate::plan_proposal::contains_plan_ready(visible)
            && reply_questions(visible).len() >= QUESTIONS_FOR_ROUND
            && !has_pending_decision_for(self.exchange.state, self.project_id(), &self.turn.speaker);
        if !asks {
            return None;
        }
        self.question_round_asked = true;
        Some(i18n::text(self.locale, "orchestrator.turnReply.questionRound").to_string())
    }
}

// Resposta que espera o usuário vira decisão curta: o texto inteiro já está na conversa, então o cartão leva só o
// título e as perguntas (uma por item da rodada), nunca a resposta inteira.
pub(super) fn human_wait_decision(visible: &str, locale: Locale) -> SlotDecision {
    let approval = is_approval_wait(visible);
    let questions: Vec<String> = reply_questions(visible)
        .into_iter()
        .take(MAX_QUESTIONS_PER_ROUND)
        .map(|question| truncate_chars(&question, QUESTION_MAX_CHARS))
        .collect();
    let title = heading(visible).unwrap_or_else(|| fallback_title(approval, locale));
    match questions.as_slice() {
        [] => SlotDecision {
            kind: kind_of(approval),
            detail: closing_paragraph(visible).filter(|closing| *closing != title).unwrap_or_default(),
            title,
            options: Vec::new(),
            questions: Vec::new(),
        },
        [single] => SlotDecision {
            kind: kind_of(approval),
            detail: if *single == title { String::new() } else { single.clone() },
            title,
            options: Vec::new(),
            questions: Vec::new(),
        },
        _ => SlotDecision {
            kind: DecisionKind::Pergunta,
            title,
            detail: String::new(),
            options: Vec::new(),
            questions: questions.into_iter().map(open_question).collect(),
        },
    }
}

fn kind_of(approval: bool) -> DecisionKind {
    if approval {
        DecisionKind::Aprovacao
    } else {
        DecisionKind::Pergunta
    }
}

fn open_question(title: String) -> DecisionQuestion {
    DecisionQuestion { title, options: Vec::new(), multi: false, recommended: None }
}

fn heading(visible: &str) -> Option<String> {
    visible
        .lines()
        .map(plain_line)
        .find(|line| !line.is_empty())
        .map(|line| truncate_chars(&line, TITLE_MAX_CHARS))
}

fn closing_paragraph(visible: &str) -> Option<String> {
    let paragraph = visible.split("\n\n").map(str::trim).filter(|block| !block.is_empty()).last()?;
    let plain = paragraph.lines().map(plain_line).collect::<Vec<_>>().join(" ");
    Some(truncate_chars(plain.trim(), DETAIL_MAX_CHARS))
}

fn fallback_title(approval: bool, locale: Locale) -> String {
    let key = if approval { "orchestrator.humanWait.approvalTitle" } else { "orchestrator.humanWait.questionTitle" };
    i18n::text(locale, key).to_string()
}

#[cfg(test)]
#[path = "../../../tests/human_wait_decision_tests.rs"]
mod tests;
