use crate::i18n::locale_from_app;
use tauri::{AppHandle, Emitter, Manager};

use crate::provider_auth::{
    logout_provider as auth_logout_provider, ProviderLoginManager, ProviderLoginState, ProviderLogoutResult,
};
use crate::provider_env::ProviderEnvRegistry;
use crate::providers::ProviderRegistry;
use crate::state::AppState;

use super::args::{ProviderIdArgs, StartProviderLoginArgs, SubmitProviderLoginCodeArgs};

pub(crate) async fn start_provider_login_exec(
    app: &AppHandle,
    args: StartProviderLoginArgs,
) -> Result<ProviderLoginState, String> {
    let config = app
        .state::<ProviderRegistry>()
        .get(&args.id)
        .map_err(|error| error.to_string())?;
    let manager = app.state::<ProviderLoginManager>();
    let env_reg = app.state::<ProviderEnvRegistry>();
    let state = manager
        .start_login(
            locale_from_app(app),
            &config,
            args.flow_id.as_deref(),
            args.api_key.as_deref(),
            &env_reg,
        )
        .await?;
    let _ = app.emit(
        crate::events::EVENT_NAME,
        crate::events::VokiaEvent::ProvidersChanged,
    );
    Ok(state)
}

pub(crate) fn get_provider_login_state_exec(
    app: &AppHandle,
    args: ProviderIdArgs,
) -> Result<Option<ProviderLoginState>, String> {
    Ok(app.state::<ProviderLoginManager>().get_state(&args.id))
}

pub(crate) async fn submit_provider_login_code_exec(
    app: &AppHandle,
    args: SubmitProviderLoginCodeArgs,
) -> Result<ProviderLoginState, String> {
    app.state::<ProviderLoginManager>()
        .submit_code(locale_from_app(app), &args.id, &args.code)
        .await
}

pub(crate) fn cancel_provider_login_exec(
    app: &AppHandle,
    args: ProviderIdArgs,
) -> Result<ProviderLoginState, String> {
    app.state::<ProviderLoginManager>().cancel_login(locale_from_app(app), &args.id)
}

pub(crate) async fn logout_provider_exec(
    app: &AppHandle,
    args: ProviderIdArgs,
) -> Result<ProviderLogoutResult, String> {
    let config = app
        .state::<ProviderRegistry>()
        .get(&args.id)
        .map_err(|error| error.to_string())?;
    let env_reg = app.state::<ProviderEnvRegistry>();
    let result = auth_logout_provider(locale_from_app(app), &config, &env_reg).await?;
    if let Some(state) = app.try_state::<AppState>() {
        state.usage.invalidate_provider(&config.id);
    }
    let _ = app.emit(
        crate::events::EVENT_NAME,
        crate::events::VokiaEvent::ProvidersChanged,
    );
    Ok(result)
}
