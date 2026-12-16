use crate::i18n::Locale;

use super::sections::{continuity_section, older_section, recent_section, work_steps_section};
use super::text::{char_len, truncate_chars};
use super::{
    HANDOFF_CONTINUITY_BUDGET, HANDOFF_MAX_CHARS, HANDOFF_OLDER_BUDGET, HANDOFF_RECENT_BUDGET,
    HANDOFF_WORK_STEPS_BUDGET,
};

const WRAPPER_OPEN: &str = "[handoff]\n";
const WRAPPER_CLOSE: &str = "\n[end handoff]";
const SECTION_SEP: &str = "\n\n";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandoffMessage {
    pub author: String,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct HandoffInput {
    pub locale: Locale,
    pub from_provider: Option<String>,
    pub to_provider: Option<String>,
    pub reason: Option<String>,
    pub objective: Option<String>,
    pub current_request: Option<String>,
    pub card_summary: Option<String>,
    pub open_plan_steps: Vec<String>,
    pub recent_messages: Vec<HandoffMessage>,
    pub older_messages: Vec<HandoffMessage>,
    pub work_steps_blocks: Vec<String>,
    pub history_pointers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandoffPacket {
    pub text: String,
    pub total_chars: usize,
    pub recent_chars: usize,
    pub older_chars: usize,
    pub work_steps_chars: usize,
    pub continuity_chars: usize,
}

// Pacote determinístico com teto de 32.000 chars e orçamentos reservados (24k recentes, 4k antigos,
// 2k [work steps], 2k continuidade/plano/ponteiros). Sobra de um bloco reservado vira mais texto recente.
pub fn build_handoff_packet(input: &HandoffInput) -> HandoffPacket {
    let wrapper_overhead = char_len(WRAPPER_OPEN) + char_len(WRAPPER_CLOSE);
    let budget = MessageBudget {
        continuity: continuity_section(input, HANDOFF_CONTINUITY_BUDGET),
        work_steps: work_steps_section(input.locale, &input.work_steps_blocks, HANDOFF_WORK_STEPS_BUDGET),
        max_body: HANDOFF_MAX_CHARS.saturating_sub(wrapper_overhead),
    };
    let (older, recent) = budget.messages(input);
    let sections = [&budget.continuity, &older, &budget.work_steps, &recent];
    let body = sections.iter().filter(|s| !s.is_empty()).map(|s| s.as_str()).collect::<Vec<_>>().join(SECTION_SEP);
    let mut text = if body.is_empty() {
        format!("{}{WRAPPER_CLOSE}", WRAPPER_OPEN.trim_end())
    } else {
        format!("{WRAPPER_OPEN}{body}{WRAPPER_CLOSE}")
    };
    if char_len(&text) > HANDOFF_MAX_CHARS {
        text = format!("{WRAPPER_OPEN}{}{WRAPPER_CLOSE}", truncate_chars(&body, budget.max_body));
    }
    HandoffPacket {
        total_chars: char_len(&text),
        text,
        recent_chars: char_len(&recent),
        older_chars: char_len(&older),
        work_steps_chars: char_len(&budget.work_steps),
        continuity_chars: char_len(&budget.continuity),
    }
}

struct MessageBudget {
    continuity: String,
    work_steps: String,
    max_body: usize,
}

impl MessageBudget {
    // Sem `older_messages` explícitas, as recentes que estouram o orçamento alimentam os excertos antigos.
    fn messages(&self, input: &HandoffInput) -> (String, String) {
        let locale = input.locale;
        let recent = &input.recent_messages;
        if !input.older_messages.is_empty() {
            let older = older_section(locale, &input.older_messages, HANDOFF_OLDER_BUDGET);
            let (recent_text, _) = recent_section(locale, recent, self.recent_budget(Some(&older), !recent.is_empty()));
            return (older, recent_text);
        }
        let (primary, overflow) = recent_section(locale, recent, self.recent_budget(None, !recent.is_empty()));
        if overflow == 0 {
            return (String::new(), primary);
        }
        let older = older_section(locale, &recent[..overflow], HANDOFF_OLDER_BUDGET);
        let (recent_text, _) = recent_section(locale, &recent[overflow..], self.recent_budget(Some(&older), true));
        (older, recent_text)
    }

    fn recent_budget(&self, older: Option<&str>, has_recent: bool) -> usize {
        let continuity_chars = char_len(&self.continuity);
        let work_steps_chars = char_len(&self.work_steps);
        let older_chars = older.map_or(0, char_len);
        let unused = HANDOFF_CONTINUITY_BUDGET.saturating_sub(continuity_chars)
            + HANDOFF_WORK_STEPS_BUDGET.saturating_sub(work_steps_chars)
            + older.map_or(0, |_| HANDOFF_OLDER_BUDGET.saturating_sub(older_chars));
        let present = [!self.continuity.is_empty(), older_chars > 0, !self.work_steps.is_empty(), has_recent];
        let separators = present.iter().filter(|p| **p).count().saturating_sub(1) * char_len(SECTION_SEP);
        (HANDOFF_RECENT_BUDGET + unused)
            .min(self.max_body.saturating_sub(continuity_chars + work_steps_chars + older_chars + separators))
    }
}
