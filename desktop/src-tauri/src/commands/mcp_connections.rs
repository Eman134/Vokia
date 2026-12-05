use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::mcp::catalog::{CatalogEntry, Transport, CATALOG};
use crate::mcp::connections::{
    secret_owner, to_external, McpConnection, McpConnectionsConfig, ProjectState,
};
use crate::mcp::McpToolClient;
use crate::orchestrator::now_millis;
use crate::provider_env::ProviderEnvRegistry;
use crate::state::AppState;

const TEST_TIMEOUT: Duration = Duration::from_secs(25);
const TEST_TOOLS_SHOWN: usize = 60;
const SECRET_NAME_HINTS: [&str; 5] = ["TOKEN", "KEY", "SECRET", "PASSWORD", "AUTH"];
const IMPORT_BEARER_KEY: &str = "TOKEN";
const BEARER_PREFIX: &str = "Bearer ";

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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TestMcpConnectionArgs {
    pub connection: McpConnection,
    #[serde(default)]
    pub secrets: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportMcpJsonArgs {
    pub json: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TestResult {
    tool_count: usize,
    tools: Vec<String>,
    elapsed_ms: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportedDraft {
    pub(crate) connection: McpConnection,
    pub(crate) secrets: BTreeMap<String, String>,
}

fn registry(app: &AppHandle) -> Result<tauri::State<'_, ProviderEnvRegistry>, String> {
    app.try_state::<ProviderEnvRegistry>()
        .ok_or_else(|| "O cofre de segredos não está disponível.".to_string())
}

fn view_of(app: &AppHandle, config: &McpConnectionsConfig) -> Result<ConnectionsView, String> {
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
            ConnectionView { connection: connection.clone(), secrets_saved }
        })
        .collect();
    Ok(ConnectionsView { servers, projects: config.projects.clone() })
}

fn with_config<T>(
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

// Os servidores entram no --mcp-config quando a sessão abre: sessão viva só vê a mudança depois de fechar e reabrir.
async fn close_live_sessions(app: &AppHandle) {
    app.state::<AppState>().sessions.close_everything().await;
}

pub(crate) fn list_mcp_catalog_exec() -> &'static [CatalogEntry] {
    CATALOG
}

pub(crate) fn list_mcp_connections_exec(app: &AppHandle) -> Result<ConnectionsView, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    view_of(app, &McpConnectionsConfig::load(db))
}

pub(crate) async fn save_mcp_connection_exec(
    app: &AppHandle,
    args: SaveMcpConnectionArgs,
) -> Result<ConnectionsView, String> {
    let registry = registry(app)?;
    let mut connection = args.connection;
    connection.consented_at = if args.consent { Some(now_millis().map_err(|error| error.to_string())?) } else { None };
    if let Some(key) = args.secrets.keys().find(|key| !connection.secret_keys.contains(key)) {
        return Err(format!("O segredo {key} não faz parte desta conexão."));
    }
    let owner = secret_owner(&connection.id);
    let kept_keys = connection.secret_keys.clone();
    let (previous, config) = with_config(app, |config| {
        let previous = config.find(&connection.id).cloned();
        config.upsert(connection)?;
        Ok(previous)
    })?;
    for (key, value) in args.secrets.iter().filter(|(_, value)| !value.trim().is_empty()) {
        registry.set_var(&owner, key, value, true)?;
    }
    for removed in previous.iter().flat_map(|old| &old.secret_keys).filter(|key| !kept_keys.contains(key)) {
        registry.delete_var(&owner, removed)?;
    }
    close_live_sessions(app).await;
    view_of(app, &config)
}

pub(crate) async fn remove_mcp_connection_exec(
    app: &AppHandle,
    args: RemoveMcpConnectionArgs,
) -> Result<ConnectionsView, String> {
    let registry = registry(app)?;
    let (removed, config) = with_config(app, |config| {
        config.remove(&args.id).ok_or_else(|| format!("Conexão \"{}\" não existe.", args.id))
    })?;
    let owner = secret_owner(&removed.id);
    for key in &removed.secret_keys {
        registry.delete_var(&owner, key)?;
    }
    close_live_sessions(app).await;
    view_of(app, &config)
}

pub(crate) async fn set_mcp_project_enabled_exec(
    app: &AppHandle,
    args: SetMcpProjectEnabledArgs,
) -> Result<ConnectionsView, String> {
    let (_, config) = with_config(app, |config| config.set_project_state(args.project_id, &args.id, args.state))?;
    app.state::<AppState>().sessions.close_project(args.project_id).await;
    view_of(app, &config)
}

pub(crate) async fn test_mcp_connection_exec(
    app: &AppHandle,
    args: TestMcpConnectionArgs,
) -> Result<TestResult, String> {
    args.connection.validate()?;
    let mut secrets = registry(app)?.resolve_env_for_provider(&secret_owner(&args.connection.id));
    secrets.extend(args.secrets.into_iter().filter(|(_, value)| !value.trim().is_empty()));
    let server = to_external(&args.connection, &secrets).ok_or_else(|| "A conexão está incompleta.".to_string())?;
    let started = Instant::now();
    let tools = tokio::time::timeout(TEST_TIMEOUT, async {
        let mut client = McpToolClient::connect(&server).await?;
        let listed = client.list_tool_names().await;
        client.close().await;
        listed
    })
    .await
    .map_err(|_| "O servidor não respondeu a tempo.".to_string())??;
    Ok(TestResult {
        tool_count: tools.len(),
        tools: tools.into_iter().take(TEST_TOOLS_SHOWN).collect(),
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}

fn slug(name: &str) -> String {
    let mapped: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' })
        .collect();
    mapped.trim_matches('-').to_string()
}

fn looks_secret(name: &str) -> bool {
    let upper = name.to_uppercase();
    SECRET_NAME_HINTS.iter().any(|hint| upper.contains(hint))
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(|item| item.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn draft_of(name: &str, entry: &Value) -> Result<ImportedDraft, String> {
    let url = entry.get("url").or_else(|| entry.get("httpUrl")).and_then(Value::as_str);
    let mut draft = McpConnection {
        id: slug(name),
        name: name.to_string(),
        catalog_id: None,
        transport: if url.is_some() { Transport::Http } else { Transport::Stdio },
        url: url.map(str::to_string),
        command: entry.get("command").and_then(Value::as_str).map(str::to_string),
        args: string_list(entry.get("args")),
        env: BTreeMap::new(),
        secret_keys: Vec::new(),
        bearer_key: None,
        default_enabled: false,
        consented_at: None,
    };
    let mut secrets = BTreeMap::new();
    for (key, value) in entry.get("env").and_then(Value::as_object).into_iter().flatten() {
        let text = value.as_str().unwrap_or_default().to_string();
        if looks_secret(key) {
            draft.secret_keys.push(key.clone());
            secrets.insert(key.clone(), text);
        } else {
            draft.env.insert(key.clone(), text);
        }
    }
    let bearer = entry
        .get("headers")
        .and_then(|headers| headers.get("Authorization"))
        .and_then(Value::as_str)
        .and_then(|value| value.strip_prefix(BEARER_PREFIX));
    if let Some(token) = bearer {
        draft.secret_keys.push(IMPORT_BEARER_KEY.to_string());
        draft.bearer_key = Some(IMPORT_BEARER_KEY.to_string());
        secrets.insert(IMPORT_BEARER_KEY.to_string(), token.to_string());
    }
    draft.validate().map_err(|error| format!("{name}: {error}"))?;
    Ok(ImportedDraft { connection: draft, secrets })
}

// Lê o formato `.mcp.json` ({"mcpServers": {...}}) só para preencher o formulário; nada é gravado.
pub(crate) fn import_mcp_json_exec(args: ImportMcpJsonArgs) -> Result<Vec<ImportedDraft>, String> {
    let root: Value = serde_json::from_str(&args.json).map_err(|error| format!("JSON inválido: {error}"))?;
    let servers = root
        .get("mcpServers")
        .and_then(Value::as_object)
        .ok_or_else(|| "O JSON precisa ter o objeto \"mcpServers\".".to_string())?;
    servers.iter().map(|(name, entry)| draft_of(name, entry)).collect()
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
        SaveMcpConnectionArgs { connection, secrets: secrets.unwrap_or_default(), consent: consent.unwrap_or(false) },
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
    set_mcp_project_enabled_exec(&app, SetMcpProjectEnabledArgs { project_id, id, state }).await
}

#[tauri::command]
pub async fn test_mcp_connection(
    app: AppHandle,
    connection: McpConnection,
    secrets: Option<BTreeMap<String, String>>,
) -> Result<TestResult, String> {
    test_mcp_connection_exec(&app, TestMcpConnectionArgs { connection, secrets: secrets.unwrap_or_default() }).await
}

#[tauri::command]
pub fn import_mcp_json(json: String) -> Result<Vec<ImportedDraft>, String> {
    import_mcp_json_exec(ImportMcpJsonArgs { json })
}
