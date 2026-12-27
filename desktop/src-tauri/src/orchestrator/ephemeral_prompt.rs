use crate::claude::TurnActivity;
use crate::db::EphemeralMessage;
use crate::i18n::{self, Locale};

use super::ephemeral_context::clip_line;
use super::work_steps::WorkStepCollector;

const USER: &str = "user";
const RECENT_VERBATIM_LIMIT: usize = 6;
const DIGEST_LINE_MAX_CHARS: usize = 140;
const RESUME_OTHER_AGENT_LIMIT: usize = 3;
// Sem participação anterior deste agente, só o fim da conversa interessa.
const UNSEEN_TAIL_LIMIT: usize = 8;
const MESSAGE_MAX_CHARS: usize = 12_000;
const MESSAGES_TOTAL_BUDGET: usize = 24_000;

// Prompt do primeiro agente de um envio: retomando a sessão dele ou abrindo uma nova com o histórico da thread.
pub(crate) struct ThreadPrompt<'a> {
    pub(crate) locale: Locale,
    pub(crate) flow_anchor: &'a str,
    pub(crate) history: &'a [EphemeralMessage],
    pub(crate) active_agent_id: &'a str,
    pub(crate) text: &'a str,
    pub(crate) needs_auto_title: bool,
}

impl ThreadPrompt<'_> {
    // O provedor já guarda a própria conversa: vão só a âncora e o que outros agentes disseram desde a última fala.
    pub(crate) fn resumed(&self) -> String {
        let mut prompt = String::new();
        let anchor = self.flow_anchor.trim();
        if !anchor.is_empty() {
            prompt.push_str(&format!("{}\n{anchor}\n\n", i18n::text(self.locale, "ephemeral.threadContext")));
        }
        let unseen = unseen_from_others(self.history, self.active_agent_id);
        if !unseen.is_empty() {
            prompt.push_str(i18n::text(self.locale, "ephemeral.otherAgentsUpdates"));
            prompt.push('\n');
            for (message, body) in within_budget(&unseen, |message| message.text.clone()) {
                prompt.push_str(&format!("{}:\n{body}\n\n", message.from_agent));
            }
        }
        prompt + &self.request()
    }

    // A âncora do flow já vai no papel, que toda sessão nova recebe.
    pub(crate) fn opening(&self) -> String {
        history_block(self.locale, self.history) + &self.request()
    }

    fn request(&self) -> String {
        let request = format!("{}: {}", i18n::text(self.locale, "ephemeral.userLabel"), self.text);
        if self.needs_auto_title {
            format!("{request}\n\n{}", i18n::text(self.locale, "ephemeral.titleInstruction"))
        } else {
            request
        }
    }
}

pub(crate) fn delegated_prompt(locale: Locale, from: &str, request: &str, user_text: &str) -> String {
    i18n::format(locale, "ephemeral.delegatedPrompt", &[("from", from), ("request", request), ("userText", user_text)])
}

// Conversa que uma sessão nova precisa conhecer: o que é antigo em uma linha, o recente com as etapas de trabalho.
pub(crate) fn history_block(locale: Locale, history: &[EphemeralMessage]) -> String {
    if history.is_empty() {
        return String::new();
    }
    let (older, recent) = history.split_at(history.len().saturating_sub(RECENT_VERBATIM_LIMIT));
    let mut block = String::new();
    if !older.is_empty() {
        block.push_str(i18n::text(locale, "ephemeral.olderHistory"));
        block.push('\n');
        for message in older {
            let line = clip_line(&message.text, DIGEST_LINE_MAX_CHARS);
            block.push_str(&format!("- {}: {line}\n", speaker(locale, message)));
        }
        block.push('\n');
    }
    block.push_str(i18n::text(locale, "ephemeral.recentMessages"));
    block.push('\n');
    let recent: Vec<&EphemeralMessage> = recent.iter().collect();
    for (message, body) in within_budget(&recent, |message| with_work_steps(locale, message)) {
        block.push_str(&format!("{}: {body}\n", speaker(locale, message)));
    }
    block.push('\n');
    block
}

fn speaker(locale: Locale, message: &EphemeralMessage) -> &str {
    if message.from_agent == USER {
        i18n::text(locale, "ephemeral.userLabel")
    } else {
        &message.from_agent
    }
}

fn with_work_steps(locale: Locale, message: &EphemeralMessage) -> String {
    let steps = message
        .activity
        .as_deref()
        .and_then(|raw| serde_json::from_str::<TurnActivity>(raw).ok())
        .and_then(|activity| WorkStepCollector::from_turn_activity(&activity).format(locale));
    match steps {
        Some(steps) => format!("{}\n{}", message.text.trim(), steps.block),
        None => message.text.clone(),
    }
}

fn unseen_from_others<'a>(history: &'a [EphemeralMessage], active_agent_id: &str) -> Vec<&'a EphemeralMessage> {
    let is_self = |message: &EphemeralMessage| message.from_agent.eq_ignore_ascii_case(active_agent_id);
    let start = match history.iter().rposition(is_self) {
        Some(last_self) => last_self + 1,
        None => history.len().saturating_sub(UNSEEN_TAIL_LIMIT),
    };
    let mut recent: Vec<&EphemeralMessage> = history[start..]
        .iter()
        .rev()
        .filter(|message| message.from_agent != USER && !is_self(message))
        .take(RESUME_OTHER_AGENT_LIMIT)
        .collect();
    recent.reverse();
    recent
}

// As mensagens mais novas têm prioridade dentro do orçamento total; a ordem da conversa é mantida.
fn within_budget<'a>(
    messages: &[&'a EphemeralMessage],
    body_of: impl Fn(&EphemeralMessage) -> String,
) -> Vec<(&'a EphemeralMessage, String)> {
    let mut remaining = MESSAGES_TOTAL_BUDGET;
    let mut kept = Vec::with_capacity(messages.len());
    for message in messages.iter().rev() {
        if remaining == 0 {
            break;
        }
        let body = clip_keeping_lines(&body_of(message), remaining.min(MESSAGE_MAX_CHARS));
        remaining = remaining.saturating_sub(body.chars().count());
        kept.push((*message, body));
    }
    kept.reverse();
    kept
}

fn clip_keeping_lines(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    match trimmed.char_indices().nth(max_chars) {
        Some((cut, _)) => format!("{}\n…", &trimmed[..cut]),
        None => trimmed.to_string(),
    }
}

#[cfg(test)]
#[path = "../../tests/ephemeral_prompt_tests.rs"]
mod tests;
