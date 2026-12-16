use std::collections::HashMap;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{self, locale_from_app};
use crate::mcp::connections::{secret_owner, McpConnection, McpConnectionsConfig, ProjectState};
use crate::provider_env::ProviderEnvRegistry;
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConnectionView {
    #[serde(flatten)]
    connection: McpConnection,
    secrets_saved: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConnectionsView {
    servers: Vec<ConnectionView>,
    projects: HashMap<String, HashMap<String, ProjectState>>,
}

pub(super) fn registry(app: &AppHandle) -> Result<tauri::State<'_, ProviderEnvRegistry>, String> {
    app.try_state::<ProviderEnvRegistry>().ok_or_else(|| {
        i18n::text(
            locale_from_app(app),
            "commandsExt.mcpConnections.vaultUnavailable",
        )
        .to_string()
    })
}

pub(super) fn view_of(
    app: &AppHandle,
    config: &McpConnectionsConfig,
) -> Result<ConnectionsView, String> {
    let registry = registry(app)?;
    let servers = config
        .servers
        .iter()
        .map(|connection| {
            let owner = secret_owner(&connection.id);
            let secrets_saved = connection
                .secret_keys
                .iter()
                .filter(|key| registry.has_saved_var(&owner, std::slice::from_ref(*key)))
                .cloned()
                .collect();
            ConnectionView {
                connection: connection.clone(),
                secrets_saved,
            }
        })
        .collect();
    Ok(ConnectionsView {
        servers,
        projects: config.projects.clone(),
    })
}

pub(super) fn with_config<T>(
    app: &AppHandle,
    change: impl FnOnce(&mut McpConnectionsConfig) -> Result<T, String>,
) -> Result<(T, McpConnectionsConfig), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let mut config = McpConnectionsConfig::load(db);
    let output = change(&mut config)?;
    config.save(db)?;
    Ok((output, config))
}

pub(super) fn load_view(app: &AppHandle) -> Result<ConnectionsView, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    view_of(app, &McpConnectionsConfig::load(db))
}

// Os servidores entram no --mcp-config quando a sessão abre: sessão viva só vê a mudança depois de fechar e reabrir.
pub(super) async fn close_live_sessions(app: &AppHandle) {
    app.state::<AppState>().sessions.close_everything().await;
}
