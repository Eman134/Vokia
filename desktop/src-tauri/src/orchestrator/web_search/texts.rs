use crate::i18n::{self, Locale};

pub fn no_search_backend_error(locale: Locale) -> String {
    i18n::text(locale, "orchestrator.webSearch.noBackend").to_string()
}

pub fn restricted_network_error(locale: Locale) -> String {
    i18n::text(locale, "orchestrator.webSearch.restrictedNetwork").to_string()
}

pub fn captcha_blocked_error(locale: Locale) -> String {
    i18n::text(locale, "orchestrator.webSearch.captchaBlocked").to_string()
}

pub(super) fn auxiliary_system_prompt(locale: Locale) -> String {
    i18n::text(locale, "orchestrator.webSearch.auxSystemPrompt").to_string()
}

pub(super) fn auxiliary_user_prompt(locale: Locale, query: &str) -> String {
    i18n::format(
        locale,
        "orchestrator.webSearch.auxUserPrompt",
        &[("query", query)],
    )
}

pub(super) fn auxiliary_timeout_error(locale: Locale) -> String {
    i18n::text(locale, "orchestrator.webSearch.auxTimeout").to_string()
}

pub(super) fn connector_timeout_error(locale: Locale) -> String {
    i18n::text(locale, "orchestrator.webSearch.connectorTimeout").to_string()
}
