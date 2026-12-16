use tauri::{AppHandle, Emitter, Manager};

use crate::i18n::locale_from_app;
use crate::provider_env::{ProviderEnvRegistry, ProviderEnvVarView};
use crate::providers::ProviderRegistry;

use super::args::{DeleteProviderEnvArgs, ProviderIdArgs, SetProviderEnvArgs};

pub(crate) fn list_provider_env_exec(
    app: &AppHandle,
    args: ProviderIdArgs,
) -> Result<Vec<ProviderEnvVarView>, String> {
    let _ = app
        .state::<ProviderRegistry>()
        .get(&args.id)
        .map_err(|error| error.to_string())?;
    Ok(app.state::<ProviderEnvRegistry>().list_vars(&args.id))
}

pub(crate) fn set_provider_env_exec(
    app: &AppHandle,
    args: SetProviderEnvArgs,
) -> Result<ProviderEnvVarView, String> {
    let _ = app
        .state::<ProviderRegistry>()
        .get(&args.id)
        .map_err(|error| error.to_string())?;
    let view = app.state::<ProviderEnvRegistry>().set_var(
        locale_from_app(app),
        &args.id,
        &args.key,
        &args.value,
        args.sensitive,
    )?;
    let _ = app.emit(
        crate::events::EVENT_NAME,
        crate::events::VokiaEvent::ProvidersChanged,
    );
    Ok(view)
}

pub(crate) fn delete_provider_env_exec(
    app: &AppHandle,
    args: DeleteProviderEnvArgs,
) -> Result<bool, String> {
    let _ = app
        .state::<ProviderRegistry>()
        .get(&args.id)
        .map_err(|error| error.to_string())?;
    let removed = app
        .state::<ProviderEnvRegistry>()
        .delete_var(&args.id, &args.key)?;
    if removed {
        let _ = app.emit(
            crate::events::EVENT_NAME,
            crate::events::VokiaEvent::ProvidersChanged,
        );
    }
    Ok(removed)
}
