mod auxiliary;
mod connector;
mod execute;
mod query;
mod response;
mod selection;
mod settings;
mod texts;

#[cfg(test)]
#[path = "../../../tests/web_search_tests.rs"]
mod tests;

pub use execute::execute_web_search;
pub(crate) use query::truncate_chars;
pub use response::WebSearchResponse;
pub use selection::is_web_search_configured_for_app;
pub use texts::restricted_network_error;

#[cfg(test)]
pub use query::{sanitize_query, step_label_for_query, MAX_WEB_SEARCH_RESPONSE_CHARS};
#[cfg(test)]
pub use response::{contains_captcha_marker, parse_search_response};
#[cfg(test)]
pub use selection::{
    has_configured_web_search_backend, select_auxiliary_provider, ProviderSelectionError,
};
#[cfg(test)]
pub use settings::{
    load_web_search_settings, McpSearchConnectorConfig, WebSearchMode, WebSearchSettings,
};
