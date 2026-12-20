use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::i18n::{self, locale_from_app};
use crate::projects::linear;
use crate::provider_env::ProviderEnvRegistry;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveLinearApiKeyArgs {
    pub api_key: String,
}

// Chave vazia remove a guardada; a variável de ambiente, se existir, continua valendo.
pub(crate) fn save_linear_api_key_exec(
    app: &AppHandle,
    args: SaveLinearApiKeyArgs,
) -> Result<bool, String> {
    let locale = locale_from_app(app);
    let registry = app.try_state::<ProviderEnvRegistry>().ok_or_else(|| {
        i18n::text(locale, "commandsExt.mcpConnections.vaultUnavailable").to_string()
    })?;
    let key = args.api_key.trim();
    if key.is_empty() {
        registry.delete_var(linear::KEY_VAULT_OWNER, linear::API_KEY_ENV)?;
    } else {
        registry.set_var(locale, linear::KEY_VAULT_OWNER, linear::API_KEY_ENV, key, true)?;
    }
    Ok(linear::api_key_configured())
}

#[tauri::command]
pub fn save_linear_api_key(app: AppHandle, api_key: String) -> Result<bool, String> {
    save_linear_api_key_exec(&app, SaveLinearApiKeyArgs { api_key })
}
