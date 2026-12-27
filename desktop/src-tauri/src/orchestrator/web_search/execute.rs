use tauri::{AppHandle, Manager};

use super::auxiliary::run_auxiliary_search;
use super::connector::run_mcp_connector_search;
use super::query::{sanitize_query, step_label_for_query};
use super::response::WebSearchResponse;
use super::selection::{provider_statuses, select_auxiliary_provider};
use super::settings::{load_web_search_settings, WebSearchMode};
use super::texts::no_search_backend_error;
use crate::db::DbState;
use crate::i18n::locale_from_app;
use crate::providers::ProviderRegistry;

pub async fn execute_web_search(
    app: &AppHandle,
    raw_query: &str,
) -> Result<WebSearchResponse, String> {
    let locale = locale_from_app(app);
    let query = sanitize_query(locale, raw_query)?;
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|err| err.to_string())?;

    let settings = load_web_search_settings(db);
    let step_label = step_label_for_query(locale, &query);
    match settings.mode {
        WebSearchMode::Disabled => Err(no_search_backend_error(locale)),
        WebSearchMode::AuxiliaryProvider => {
            let providers = app
                .state::<ProviderRegistry>()
                .list()
                .map_err(|err| err.to_string())?;
            let statuses = provider_statuses(locale, &providers);
            let provider = select_auxiliary_provider(
                &providers,
                &statuses,
                settings.auxiliary_provider_id.as_deref(),
            )
            .map_err(|error| error.message(locale))?;
            run_auxiliary_search(app, locale, &provider, &query, &step_label).await
        }
        WebSearchMode::McpConnector => {
            let connector = settings
                .mcp_connector
                .as_ref()
                .filter(|cfg| cfg.is_configured())
                .ok_or_else(|| no_search_backend_error(locale))?;
            run_mcp_connector_search(locale, connector, &query, &step_label).await
        }
    }
}
