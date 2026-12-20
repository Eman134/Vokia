use crate::i18n::Locale;

use super::budget::HandoffBudgets;
use super::history_tree::history_tree_section;
use super::sections::{continuity_section, recent_section, work_steps_section};
use super::text::{char_len, truncate_chars};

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

pub fn build_handoff_packet(input: &HandoffInput) -> HandoffPacket {
    build_handoff_packet_with(input, HandoffBudgets::default())
}

// Pacote determinístico em camadas: continuidade, histórico antigo em árvore de resumos, etapas de trabalho e
// mensagens recentes. O teto e as fatias vêm de `budgets` (padrão 32.000 chars: 24k recentes, 4k antigos, 2k
// etapas, 2k continuidade). Sobra de um bloco reservado vira mais texto recente.
pub fn build_handoff_packet_with(input: &HandoffInput, budgets: HandoffBudgets) -> HandoffPacket {
    let wrapper_overhead = char_len(WRAPPER_OPEN) + char_len(WRAPPER_CLOSE);
    let budget = MessageBudget {
        continuity: continuity_section(input, budgets.continuity),
        work_steps: work_steps_section(input.locale, &input.work_steps_blocks, budgets.work_steps),
        max_body: budgets.max.saturating_sub(wrapper_overhead),
        budgets,
    };
    let (older, recent) = budget.messages(input);
    let sections = [&budget.continuity, &older, &budget.work_steps, &recent];
    let body = sections.iter().filter(|s| !s.is_empty()).map(|s| s.as_str()).collect::<Vec<_>>().join(SECTION_SEP);
    let mut text = if body.is_empty() {
        format!("{}{WRAPPER_CLOSE}", WRAPPER_OPEN.trim_end())
    } else {
        format!("{WRAPPER_OPEN}{body}{WRAPPER_CLOSE}")
    };
    if char_len(&text) > budgets.max {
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
    budgets: HandoffBudgets,
}

impl MessageBudget {
    // Sem `older_messages` explícitas, as recentes que estouram o orçamento alimentam os excertos antigos.
    fn messages(&self, input: &HandoffInput) -> (String, String) {
        let locale = input.locale;
        let recent = &input.recent_messages;
        if !input.older_messages.is_empty() {
            let older = history_tree_section(locale, &input.older_messages, self.budgets.older);
            let (recent_text, _) = recent_section(locale, recent, self.recent_budget(Some(&older), !recent.is_empty()));
            return (older, recent_text);
        }
        let (primary, overflow) = recent_section(locale, recent, self.recent_budget(None, !recent.is_empty()));
        if overflow == 0 {
            return (String::new(), primary);
        }
        let older = history_tree_section(locale, &recent[..overflow], self.budgets.older);
        let (recent_text, _) = recent_section(locale, &recent[overflow..], self.recent_budget(Some(&older), true));
        (older, recent_text)
    }

    fn recent_budget(&self, older: Option<&str>, has_recent: bool) -> usize {
        let continuity_chars = char_len(&self.continuity);
        let work_steps_chars = char_len(&self.work_steps);
        let older_chars = older.map_or(0, char_len);
        let unused = self.budgets.continuity.saturating_sub(continuity_chars)
            + self.budgets.work_steps.saturating_sub(work_steps_chars)
            + older.map_or(0, |_| self.budgets.older.saturating_sub(older_chars));
        let present = [!self.continuity.is_empty(), older_chars > 0, !self.work_steps.is_empty(), has_recent];
        let separators = present.iter().filter(|p| **p).count().saturating_sub(1) * char_len(SECTION_SEP);
        (self.budgets.recent + unused)
            .min(self.max_body.saturating_sub(continuity_chars + work_steps_chars + older_chars + separators))
    }
}
