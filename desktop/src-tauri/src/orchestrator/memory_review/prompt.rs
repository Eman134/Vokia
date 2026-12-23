use crate::db::{
    ProjectMemory, ReviewMessageEntry,
};

use crate::i18n::{self, Locale};

use super::limits::{MAX_MEMORIES_CHARS, MAX_MESSAGES_CHARS, MAX_WORK_STEPS, MAX_WORK_STEPS_CHARS};
use super::redaction::{redact_secrets, truncate_chars, truncate_tail_chars};
use super::skills::LocalSkillSummary;

pub(super) fn is_failure_recovery_block(block: &str) -> bool {
    let lower = block.to_ascii_lowercase();
    let has_failure = lower.contains("failed")
        || lower.contains("falhou")
        || lower.contains("error")
        || lower.contains("erro")
        || block.contains('✗');
    let has_recovery = lower.contains("ok")
        || lower.contains("pass")
        || lower.contains("success")
        || lower.contains("sucesso")
        || block.contains('✓');
    has_failure && has_recovery
}

/// Prioritizes failure -> recovery `[work steps]` blocks up to `MAX_WORK_STEPS` (80).
pub fn prioritize_work_steps(blocks: &[String], max_steps: usize) -> Vec<String> {
    let mut prioritized = Vec::new();
    let mut regular = Vec::new();
    for block in blocks {
        let redacted = redact_secrets(block);
        if is_failure_recovery_block(&redacted) {
            prioritized.push(redacted);
        } else {
            regular.push(redacted);
        }
    }
    prioritized.extend(regular);
    prioritized.truncate(max_steps);
    prioritized
}

pub fn build_review_prompt(
    locale: Locale,
    memories: &[ProjectMemory],
    messages: &[ReviewMessageEntry],
    work_steps: &[String],
    skills: &[LocalSkillSummary],
    card_id: Option<&str>,
    agent: Option<&str>,
) -> String {
    let context = format!("card_id: {}, agent: {}", card_id.unwrap_or("none"), agent.unwrap_or("none"));
    i18n::format(
        locale,
        "memoryReview.prompt.body",
        &[
            ("context", &context),
            ("memories", &memories_section(locale, memories)),
            ("skills", &skills_section(locale, skills)),
            ("workSteps", &work_steps_section(locale, work_steps)),
            ("messages", &messages_section(locale, messages)),
        ],
    )
}

fn memories_section(locale: Locale, memories: &[ProjectMemory]) -> String {
    let mut buf = String::new();
    for mem in memories {
        let tag = if mem.is_protected() { i18n::text(locale, "memoryReview.prompt.manualPinnedTag") } else { mem.origin_type.as_str() };
        let line = format!("- [{}] ({}) {}\n", mem.id, tag, redact_secrets(&mem.fact));
        if buf.chars().count() + line.chars().count() > MAX_MEMORIES_CHARS {
            break;
        }
        buf.push_str(&line);
    }
    if buf.is_empty() {
        i18n::text(locale, "memoryReview.prompt.noMemories").to_string()
    } else {
        truncate_chars(&buf, MAX_MEMORIES_CHARS)
    }
}

// Mensagens mais recentes valem mais: o corte descarta o começo.
fn messages_section(locale: Locale, messages: &[ReviewMessageEntry]) -> String {
    let mut buf = String::new();
    for msg in messages {
        let card_tag = msg
            .item_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|c| i18n::format(locale, "memoryReview.prompt.cardTag", &[("card", c)]))
            .unwrap_or_default();
        buf.push_str(&format!("[{} -> {}{}] {}\n", msg.from_agent, msg.to_agent, card_tag, redact_secrets(&msg.text)));
    }
    if buf.is_empty() {
        i18n::text(locale, "memoryReview.prompt.noMessages").to_string()
    } else {
        truncate_tail_chars(&buf, MAX_MESSAGES_CHARS)
    }
}

fn work_steps_section(locale: Locale, work_steps: &[String]) -> String {
    let selected = prioritize_work_steps(work_steps, MAX_WORK_STEPS);
    if selected.is_empty() {
        i18n::text(locale, "memoryReview.prompt.noWorkSteps").to_string()
    } else {
        truncate_tail_chars(&selected.join("\n"), MAX_WORK_STEPS_CHARS)
    }
}

fn skills_section(locale: Locale, skills: &[LocalSkillSummary]) -> String {
    if skills.is_empty() {
        return i18n::text(locale, "memoryReview.prompt.noSkills").to_string();
    }
    skills
        .iter()
        .map(|s| format!("- {} ({}): {}", s.slug, s.scope.as_str(), s.preview))
        .collect::<Vec<_>>()
        .join("\n")
}
