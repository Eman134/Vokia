use crate::i18n::{locale_from_app, Locale};
use tauri::{AppHandle, Manager};

use crate::provider_auth::{
    diagnose_provider_quick, diagnose_provider_sync, ProviderDiagnosticResult,
    ProviderDiagnosticState,
};
use crate::provider_env::ProviderEnvRegistry;
use crate::providers::{
    ProviderConfig, ProviderRegistry,
};

use super::args::OptionalProviderIdArgs;
use super::model::{ProviderConnectionStatus, ProviderStatusSummary, ProviderWithStatus};

pub(super) fn map_diagnostic_to_connection_status(state: ProviderDiagnosticState) -> ProviderConnectionStatus {
    match state {
        ProviderDiagnosticState::Connected => ProviderConnectionStatus::Connected,
        ProviderDiagnosticState::InstalledSignedOut => ProviderConnectionStatus::SignedOut,
        ProviderDiagnosticState::NotInstalled => ProviderConnectionStatus::Missing,
        ProviderDiagnosticState::Error => ProviderConnectionStatus::Error,
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn evaluate_provider_status(
    locale: Locale,
    config: &ProviderConfig,
) -> (bool, ProviderConnectionStatus, Option<String>) {
    let diag = diagnose_provider_sync(locale, config, None);
    (
        diag.installed,
        map_diagnostic_to_connection_status(diag.state),
        diag.detail,
    )
}

pub(super) fn diagnose_with_app(app: &AppHandle, config: &ProviderConfig) -> ProviderDiagnosticResult {
    let env_reg = app.try_state::<ProviderEnvRegistry>();
    diagnose_provider_sync(locale_from_app(app), config, env_reg.as_deref())
}

pub(crate) fn list_providers_exec(app: &AppHandle) -> Result<Vec<ProviderWithStatus>, String> {
    let list = app
        .state::<ProviderRegistry>()
        .list()
        .map_err(|error| error.to_string())?;
    let locale = locale_from_app(app);
    let env_registry = app.try_state::<ProviderEnvRegistry>();
    Ok(list
        .into_iter()
        .map(|config| {
            let diag = diagnose_provider_quick(locale, &config, env_registry.as_deref());
            ProviderWithStatus {
                config,
                installed: diag.installed,
                connection_status: map_diagnostic_to_connection_status(diag.state),
                diagnostic_state: diag.state,
                version: diag.version,
                executable_path: diag.executable_path,
                executable_source: diag.executable_source,
                error_category: diag.error_category,
                status_detail: diag.detail,
            }
        })
        .collect())
}

pub(crate) fn check_provider_status_exec(
    app: &AppHandle,
    args: OptionalProviderIdArgs,
) -> Result<Vec<ProviderStatusSummary>, String> {
    let registry = app.state::<ProviderRegistry>();
    let configs = match args.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => vec![registry.get(id).map_err(|error| error.to_string())?],
        None => registry.list().map_err(|error| error.to_string())?,
    };
    Ok(configs
        .into_iter()
        .map(|config| {
            let diag = diagnose_with_app(app, &config);
            let supports_free_without_login = config
                .auth_probe
                .as_ref()
                .is_some_and(|probe| probe.free_without_login);
            ProviderStatusSummary {
                id: config.id,
                label: config.label,
                installed: diag.installed,
                connection_status: map_diagnostic_to_connection_status(diag.state),
                diagnostic_state: diag.state,
                version: diag.version,
                executable_path: diag.executable_path,
                executable_source: diag.executable_source,
                error_category: diag.error_category,
                status_detail: diag.detail,
                install_hint: config.install_hint,
                connect_hint: config.connect_hint,
                supports_free_without_login,
            }
        })
        .collect())
}
