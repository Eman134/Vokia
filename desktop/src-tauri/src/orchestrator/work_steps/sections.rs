use crate::i18n::{self, Locale};

use super::block::trim_block_to_budget;
use super::handoff::{HandoffInput, HandoffMessage};
use super::redact::redact_work_step_text;
use super::text::{char_len, collapse_whitespace, fit_lines_to_budget, preserve_head_and_tail, truncate_chars};

const OBJECTIVE_MAX_CHARS: usize = 280;
const PLAN_STEP_MAX_CHARS: usize = 140;
const CARD_MAX_CHARS: usize = 360;
const REQUEST_MAX_CHARS: usize = 360;
const HISTORY_POINTER_MAX_CHARS: usize = 200;
const MAX_OPEN_PLAN_STEPS: usize = 10;
const DEFAULT_OLDER_EXCERPT_CHARS: usize = 480;
// Abaixo disso a seção só teria o cabeçalho e um fiapo de mensagem.
const MIN_SECTION_BODY_CHARS: usize = 16;
const MIN_ENTRY_TEXT_CHARS: usize = 8;
// Mensagem recente grande ainda entra cortada no meio se sobrar pelo menos isto.
const MIN_RECENT_PARTIAL_CHARS: usize = 240;

fn clean(text: &str) -> String {
    collapse_whitespace(&redact_work_step_text(text))
}

fn non_blank(value: Option<&String>) -> Option<&str> {
    value.map(|v| v.trim()).filter(|v| !v.is_empty())
}

fn labeled(locale: Locale, key: &str, text: &str, max_chars: usize) -> String {
    i18n::format(locale, key, &[("text", &truncate_chars(&clean(text), max_chars))])
}

pub(super) fn continuity_section(input: &HandoffInput, budget: usize) -> String {
    let locale = input.locale;
    let mut lines: Vec<String> = provider_line(input).into_iter().collect();
    if let Some(objective) = non_blank(input.objective.as_ref()) {
        lines.push(labeled(locale, "orchestrator.handoff.objective", objective, OBJECTIVE_MAX_CHARS));
    }
    if !input.open_plan_steps.is_empty() {
        lines.push(i18n::text(locale, "orchestrator.handoff.openSteps").to_string());
        lines.extend(
            input.open_plan_steps.iter().take(MAX_OPEN_PLAN_STEPS).map(|step| clean(step)).filter(|s| !s.is_empty())
                .map(|step| format!("- {}", truncate_chars(&step, PLAN_STEP_MAX_CHARS))),
        );
    }
    if let Some(card) = non_blank(input.card_summary.as_ref()) {
        lines.push(labeled(locale, "orchestrator.handoff.card", card, CARD_MAX_CHARS));
    }
    if let Some(request) = non_blank(input.current_request.as_ref()) {
        lines.push(labeled(locale, "orchestrator.handoff.currentRequest", request, REQUEST_MAX_CHARS));
    }
    lines.push(i18n::text(locale, "orchestrator.handoff.continuity").to_string());
    if input.history_pointers.is_empty() {
        lines.push(i18n::text(locale, "orchestrator.handoff.historyHint").to_string());
    } else {
        lines.extend(
            input.history_pointers.iter().filter(|p| !clean(p).is_empty())
                .map(|p| labeled(locale, "orchestrator.handoff.historyPointer", p, HISTORY_POINTER_MAX_CHARS)),
        );
    }
    fit_lines_to_budget(&lines, budget)
}

fn provider_line(input: &HandoffInput) -> Option<String> {
    let redact = |value: &str| redact_work_step_text(value.trim());
    match (&input.from_provider, &input.to_provider) {
        (Some(from), Some(to)) => {
            let reason = non_blank(input.reason.as_ref())
                .map(|reason| format!(" ({})", redact_work_step_text(reason)))
                .unwrap_or_default();
            Some(i18n::format(
                input.locale,
                "orchestrator.handoff.providerSwitch",
                &[("from", &redact(from)), ("to", &redact(to)), ("reason", &reason)],
            ))
        }
        (None, Some(to)) => {
            Some(i18n::format(input.locale, "orchestrator.handoff.replacementSession", &[("to", &redact(to))]))
        }
        _ => None,
    }
}

// Mantém os blocos mais recentes; se nem o último cabe, ele é recompactado no orçamento.
pub(super) fn work_steps_section(locale: Locale, blocks: &[String], budget: usize) -> String {
    let cleaned: Vec<String> =
        blocks.iter().map(|b| redact_work_step_text(b.trim())).filter(|b| !b.is_empty()).collect();
    if budget == 0 {
        return String::new();
    }
    let mut chosen_rev: Vec<String> = Vec::new();
    let mut used = 0usize;
    for block in cleaned.iter().rev() {
        let len = char_len(block);
        let sep = usize::from(!chosen_rev.is_empty());
        if used + sep + len <= budget {
            used += sep + len;
            chosen_rev.push(block.clone());
            continue;
        }
        if chosen_rev.is_empty() {
            chosen_rev.extend(trim_block_to_budget(locale, block, budget));
        }
        break;
    }
    chosen_rev.reverse();
    chosen_rev.join("\n")
}

fn entry_prefix(author: &str) -> String {
    let author = clean(author);
    if author.is_empty() { "- ".to_string() } else { format!("- {author}: ") }
}

fn with_header(locale: Locale, key: &str, entries_rev: Vec<String>) -> String {
    let entries: Vec<String> = entries_rev.into_iter().rev().collect();
    format!("{}\n{}", i18n::text(locale, key), entries.join("\n"))
}

fn body_budget(locale: Locale, key: &str, budget: usize) -> Option<usize> {
    let header_len = char_len(i18n::text(locale, key)) + 1;
    (budget > header_len + MIN_SECTION_BODY_CHARS).then(|| budget - header_len)
}

pub(super) fn older_section(locale: Locale, messages: &[HandoffMessage], budget: usize) -> String {
    const KEY: &str = "orchestrator.handoff.olderHeader";
    let Some(body_budget) = body_budget(locale, KEY, budget).filter(|_| !messages.is_empty()) else {
        return String::new();
    };
    let mut chosen_rev: Vec<String> = Vec::new();
    let mut used = 0usize;
    for msg in messages.iter().rev() {
        let text = clean(&msg.text);
        if text.is_empty() {
            continue;
        }
        let prefix = entry_prefix(&msg.author);
        let sep = usize::from(!chosen_rev.is_empty());
        let remaining = body_budget.saturating_sub(used + sep);
        if remaining <= char_len(&prefix) + MIN_ENTRY_TEXT_CHARS {
            break;
        }
        let max_text = remaining.saturating_sub(char_len(&prefix)).min(DEFAULT_OLDER_EXCERPT_CHARS);
        let entry = format!("{prefix}{}", preserve_head_and_tail(locale, &text, max_text));
        let entry_len = char_len(&entry);
        if used + sep + entry_len > body_budget {
            break;
        }
        used += sep + entry_len;
        chosen_rev.push(entry);
    }
    if chosen_rev.is_empty() {
        return String::new();
    }
    with_header(locale, KEY, chosen_rev)
}

// Devolve a seção e quantas mensagens mais antigas ficaram de fora.
pub(super) fn recent_section(locale: Locale, messages: &[HandoffMessage], budget: usize) -> (String, usize) {
    const KEY: &str = "orchestrator.handoff.recentHeader";
    let Some(body_budget) = body_budget(locale, KEY, budget).filter(|_| !messages.is_empty()) else {
        return (String::new(), messages.len());
    };
    let mut chosen_rev: Vec<String> = Vec::new();
    let mut used = 0usize;
    let mut included = 0usize;
    for msg in messages.iter().rev() {
        let text = redact_work_step_text(msg.text.trim());
        if text.is_empty() {
            included += 1;
            continue;
        }
        let prefix = entry_prefix(&msg.author);
        let sep = usize::from(!chosen_rev.is_empty());
        let remaining = body_budget.saturating_sub(used + sep);
        let prefix_len = char_len(&prefix);
        if remaining <= prefix_len + MIN_ENTRY_TEXT_CHARS {
            break;
        }
        let entry = if prefix_len + char_len(&text) <= remaining {
            format!("{prefix}{text}")
        } else if chosen_rev.is_empty() || remaining >= MIN_RECENT_PARTIAL_CHARS {
            format!("{prefix}{}", preserve_head_and_tail(locale, &text, remaining.saturating_sub(prefix_len)))
        } else {
            break;
        };
        let entry_len = char_len(&entry);
        if used + sep + entry_len > body_budget {
            break;
        }
        used += sep + entry_len;
        chosen_rev.push(entry);
        included += 1;
    }
    if chosen_rev.is_empty() {
        return (String::new(), messages.len());
    }
    (with_header(locale, KEY, chosen_rev), messages.len().saturating_sub(included))
}
