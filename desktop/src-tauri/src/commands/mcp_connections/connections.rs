use std::collections::BTreeMap;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};

use super::store::{
    close_live_sessions, load_view, registry, view_of, with_config, ConnectionsView,
};
use crate::i18n::{self, locale_from_app};
use crate::mcp::catalog::{CatalogEntry, CATALOG};
use crate::mcp::connections::{secret_owner, McpConnection, ProjectState};
use crate::orchestrator::now_millis;
use crate::state::AppState;

const CONNECTIONS_CHANGED_EVENT: &str = "mcp-connections-changed";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveMcpConnectionArgs {
    pub connection: McpConnection,
    // Valores novos de segredo; chave ausente ou vazia mantém o que já está no cofre.
    #[serde(default)]
    pub secrets: BTreeMap<String, String>,
    // A pessoa confirmou o comando ou a URL exatos nesta chamada.
    #[serde(default)]
    pub consent: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemoveMcpConnectionArgs {
    pub id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetMcpProjectEnabledArgs {
    pub project_id: i64,
    pub id: String,
    // Ausente devolve o servidor ao padrão global.
    pub state: Option<ProjectState>,
}

pub(crate) fn list_mcp_catalog_exec() -> &'static [CatalogEntry] {
    CATALOG
}

pub(crate) fn list_mcp_connections_exec(app: &AppHandle) -> Result<ConnectionsView, String> {
    load_view(app)
}

pub(crate) async fn save_mcp_connection_exec(
    app: &AppHandle,
    args: SaveMcpConnectionArgs,
) -> Result<ConnectionsView, String> {
    let registry = registry(app)?;
    let mut connection = args.connection;
    connection.consented_at = if args.consent {
        Some(now_millis().map_err(|error| error.to_string())?)
    } else {
        None
    };
    if let Some(key) = args
        .secrets
        .keys()
        .find(|key| !connection.secret_keys.contains(key))
    {
        return Err(i18n::format(
            locale_from_app(app),
            "commandsExt.mcpConnections.secretNotInConnection",
            &[("key", key)],
        ));
    }
    let owner = secret_owner(&connection.id);
    let kept_keys = connection.secret_keys.clone();
    let (previous, config) = with_config(app, |config| {
        let previous = config.find(&connection.id).cloned();
        config.upsert(connection)?;
        Ok(previous)
    })?;
    for (key, value) in args
        .secrets
        .iter()
        .filter(|(_, value)| !value.trim().is_empty())
    {
        registry.set_var(locale_from_app(app), &owner, key, value, true)?;
    }
    for removed in previous
        .iter()
        .flat_map(|old| &old.secret_keys)
        .filter(|key| !kept_keys.contains(key))
    {
        registry.delete_var(&owner, removed)?;
    }
    close_live_sessions(app).await;
    let _ = app.emit(CONNECTIONS_CHANGED_EVENT, ());
    view_of(app, &config)
}

pub(crate) async fn remove_mcp_connection_exec(
    app: &AppHandle,
    args: RemoveMcpConnectionArgs,
) -> Result<ConnectionsView, String> {
    let locale = locale_from_app(app);
    let registry = registry(app)?;
    let (removed, config) = with_config(app, |config| {
        config.remove(&args.id).ok_or_else(|| {
            i18n::format(
                locale,
                "commandsExt.mcpConnections.connectionNotFound",
                &[("id", &args.id)],
            )
        })
    })?;
    let owner = secret_owner(&removed.id);
    for key in &removed.secret_keys {
        registry.delete_var(&owner, key)?;
    }
    close_live_sessions(app).await;
    let _ = app.emit(CONNECTIONS_CHANGED_EVENT, ());
    view_of(app, &config)
}

pub(crate) async fn set_mcp_project_enabled_exec(
    app: &AppHandle,
    args: SetMcpProjectEnabledArgs,
) -> Result<ConnectionsView, String> {
    let (_, config) = with_config(app, |config| {
        config.set_project_state(args.project_id, &args.id, args.state)
    })?;
    app.state::<AppState>()
        .sessions
        .close_project(args.project_id)
        .await;
    let _ = app.emit(CONNECTIONS_CHANGED_EVENT, ());
    view_of(app, &config)
}

#[tauri::command]
pub fn list_mcp_catalog() -> &'static [CatalogEntry] {
    list_mcp_catalog_exec()
}

#[tauri::command]
pub fn list_mcp_connections(app: AppHandle) -> Result<ConnectionsView, String> {
    list_mcp_connections_exec(&app)
}

#[tauri::command]
pub async fn save_mcp_connection(
    app: AppHandle,
    connection: McpConnection,
    secrets: Option<BTreeMap<String, String>>,
    consent: Option<bool>,
) -> Result<ConnectionsView, String> {
    save_mcp_connection_exec(
        &app,
        SaveMcpConnectionArgs {
            connection,
            secrets: secrets.unwrap_or_default(),
            consent: consent.unwrap_or(false),
        },
    )
    .await
}

#[tauri::command]
pub async fn remove_mcp_connection(app: AppHandle, id: String) -> Result<ConnectionsView, String> {
    remove_mcp_connection_exec(&app, RemoveMcpConnectionArgs { id }).await
}

#[tauri::command]
pub async fn set_mcp_project_enabled(
    app: AppHandle,
    project_id: i64,
    id: String,
    state: Option<ProjectState>,
) -> Result<ConnectionsView, String> {
    set_mcp_project_enabled_exec(
        &app,
        SetMcpProjectEnabledArgs {
            project_id,
            id,
            state,
        },
    )
    .await
}
