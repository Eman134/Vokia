use tauri::{AppHandle, Manager};

use super::settings::{
    load_web_search_settings, McpSearchConnectorConfig, WebSearchMode, WebSearchSettings,
};
use crate::commands::providers::{evaluate_provider_status, ProviderConnectionStatus};
use crate::db::DbState;
use crate::i18n::{self, Locale};
use crate::providers::{ProviderConfig, ProviderRegistry};

use super::texts::no_search_backend_error;

pub type ProviderStatuses = Vec<(String, bool, ProviderConnectionStatus)>;

#[derive(Debug, PartialEq, Eq)]
pub enum ProviderSelectionError {
    NotFound(String),
    Unavailable(String),
    NoneConfigured,
}

impl ProviderSelectionError {
    pub fn message(&self, locale: Locale) -> String {
        match self {
            Self::NotFound(id) => i18n::format(
                locale,
                "orchestrator.webSearch.auxProviderNotFound",
                &[("id", id)],
            ),
            Self::Unavailable(label) => i18n::format(
                locale,
                "orchestrator.webSearch.auxProviderUnavailable",
                &[("label", label)],
            ),
            Self::NoneConfigured => no_search_backend_error(locale),
        }
    }
}

pub(super) fn provider_statuses(locale: Locale, providers: &[ProviderConfig]) -> ProviderStatuses {
    providers
        .iter()
        .map(|provider| {
            let (installed, status, _) = evaluate_provider_status(locale, provider);
            (provider.id.clone(), installed, status)
        })
        .collect()
}

pub fn select_auxiliary_provider(
    providers: &[ProviderConfig],
    statuses: &[(String, bool, ProviderConnectionStatus)],
    preferred_id: Option<&str>,
) -> Result<ProviderConfig, ProviderSelectionError> {
    let is_connected = |id: &str| {
        statuses
            .iter()
            .find(|(pid, _, _)| pid == id)
            .is_some_and(|(_, installed, status)| {
                *installed && *status == ProviderConnectionStatus::Connected
            })
    };
    let usable = |p: &&ProviderConfig| p.enabled && p.has_native_web_search && is_connected(&p.id);

    if let Some(id) = preferred_id.map(str::trim).filter(|s| !s.is_empty()) {
        let provider = providers
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| ProviderSelectionError::NotFound(id.to_string()))?;
        return if usable(&provider) {
            Ok(provider.clone())
        } else {
            Err(ProviderSelectionError::Unavailable(provider.label.clone()))
        };
    }

    providers
        .iter()
        .filter(usable)
        .min_by(|a, b| {
            a.display_order
                .unwrap_or(u32::MAX)
                .cmp(&b.display_order.unwrap_or(u32::MAX))
                .then_with(|| a.id.cmp(&b.id))
        })
        .cloned()
        .ok_or(ProviderSelectionError::NoneConfigured)
}

pub fn has_configured_web_search_backend(
    settings: &WebSearchSettings,
    providers: &[ProviderConfig],
    statuses: &[(String, bool, ProviderConnectionStatus)],
) -> bool {
    match settings.mode {
        WebSearchMode::Disabled => false,
        WebSearchMode::AuxiliaryProvider => select_auxiliary_provider(
            providers,
            statuses,
            settings.auxiliary_provider_id.as_deref(),
        )
        .is_ok(),
        WebSearchMode::McpConnector => settings
            .mcp_connector
            .as_ref()
            .is_some_and(McpSearchConnectorConfig::is_configured),
    }
}

pub fn is_web_search_configured_for_app(app: &AppHandle) -> bool {
    let db_state = app.state::<DbState>();
    let Ok(db) = db_state.require() else {
        return false;
    };
    let settings = load_web_search_settings(db);
    let Ok(providers) = app.state::<ProviderRegistry>().list() else {
        return false;
    };
    has_configured_web_search_backend(&settings, &providers, &provider_statuses(i18n::locale_from_app(app), &providers))
}
