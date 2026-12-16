use crate::i18n::{self, Locale};
use crate::orchestrator::step_labels::{label_for_action, redact_secrets, StepAction};

pub const MAX_WEB_SEARCH_QUERY_CHARS: usize = 400;
pub const MAX_WEB_SEARCH_RESPONSE_CHARS: usize = 6_000;
pub const MAX_WEB_SEARCH_SUMMARY_CHARS: usize = 2_400;
pub const MAX_WEB_SEARCH_SOURCES: usize = 8;

pub fn sanitize_query(locale: Locale, raw: &str) -> Result<String, String> {
    let redacted = redact_secrets(raw);
    let collapsed: String = redacted.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        return Err(i18n::text(locale, "orchestrator.webSearch.emptyQuery").to_string());
    }
    Ok(truncate_chars(trimmed, MAX_WEB_SEARCH_QUERY_CHARS))
}

pub fn step_label_for_query(locale: Locale, query: &str) -> String {
    label_for_action(StepAction::WebSearch { query: Some(query) }).unwrap_or_else(|| {
        i18n::text(locale, "orchestrator.webSearch.defaultStepLabel").to_string()
    })
}

pub(crate) fn truncate_chars(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        return input.to_string();
    }
    let mut out: String = input.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
