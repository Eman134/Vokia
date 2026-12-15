use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::agents::Agent;
use crate::db::DbState;
use crate::events::Speaker;
use crate::mcp::catalog::{CatalogEntry, Transport, CATALOG};
use crate::mcp::connections::{
    secret_owner, to_external, McpConnection, McpConnectionsConfig, ProjectState,
};
use crate::mcp::McpToolClient;
use crate::orchestrator::{emit_message, now_millis, MessageScope};
use crate::provider_env::ProviderEnvRegistry;
use crate::session_key::SessionKey;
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConfigureConnectorArgs {
    pub name: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub transport: Option<Transport>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub secrets: BTreeMap<String, String>,
    #[serde(default)]
    pub bearer_key: Option<String>,
    #[serde(default)]
    pub default_enabled: Option<bool>,
    #[serde(default)]
    pub enable_in_project: Option<bool>,
    #[serde(default)]
    pub test: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConfigureConnectorResult {
    pub id: String,
    pub name: String,
    pub transport: Transport,
    pub enabled: bool,
    pub tool_count: Option<usize>,
    pub tools: Vec<String>,
    pub test_error: Option<String>,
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
    let locale = crate::i18n::locale_from_app(app);
    app.try_state::<ProviderEnvRegistry>()
        .ok_or_else(|| crate::i18n::text(locale, "commandsExt.mcpConnections.vaultUnavailable").to_string())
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
    let locale = crate::i18n::locale_from_app(app);
    if let Some(key) = args.secrets.keys().find(|key| !connection.secret_keys.contains(key)) {
        return Err(crate::i18n::format(
            locale,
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
    for (key, value) in args.secrets.iter().filter(|(_, value)| !value.trim().is_empty()) {
        registry.set_var(&owner, key, value, true)?;
    }
    for removed in previous.iter().flat_map(|old| &old.secret_keys).filter(|key| !kept_keys.contains(key)) {
        registry.delete_var(&owner, removed)?;
    }
    close_live_sessions(app).await;
    let _ = app.emit("mcp-connections-changed", ());
    view_of(app, &config)
}

pub(crate) async fn remove_mcp_connection_exec(
    app: &AppHandle,
    args: RemoveMcpConnectionArgs,
) -> Result<ConnectionsView, String> {
    let locale = crate::i18n::locale_from_app(app);
    let registry = registry(app)?;
    let (removed, config) = with_config(app, |config| {
        config.remove(&args.id).ok_or_else(|| {
            crate::i18n::format(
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
    let _ = app.emit("mcp-connections-changed", ());
    view_of(app, &config)
}

pub(crate) async fn set_mcp_project_enabled_exec(
    app: &AppHandle,
    args: SetMcpProjectEnabledArgs,
) -> Result<ConnectionsView, String> {
    let (_, config) = with_config(app, |config| config.set_project_state(args.project_id, &args.id, args.state))?;
    app.state::<AppState>().sessions.close_project(args.project_id).await;
    let _ = app.emit("mcp-connections-changed", ());
    view_of(app, &config)
}

pub(crate) async fn configure_connector_exec(
    app: &AppHandle,
    caller: Option<Agent>,
    bound_project_id: Option<i64>,
    args: ConfigureConnectorArgs,
) -> Result<ConfigureConnectorResult, String> {
    let locale = crate::i18n::locale_from_app(app);
    let trimmed_name = args.name.trim();
    if trimmed_name.is_empty() {
        return Err(crate::i18n::text(locale, "commandsExt.mcpConnections.nameRequired").to_string());
    }
    let id = args
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(slug)
        .unwrap_or_else(|| slug(trimmed_name));
    if id.is_empty() {
        return Err(crate::i18n::text(locale, "commandsExt.mcpConnections.invalidId").to_string());
    }
    let transport = args.transport.unwrap_or_else(|| {
        if args.url.as_deref().is_some_and(|u| !u.trim().is_empty()) {
            Transport::Http
        } else {
            Transport::Stdio
        }
    });
    let mut secret_keys: Vec<String> = args.secrets.keys().cloned().collect();
    let bearer_key = match transport {
        Transport::Http => args
            .bearer_key
            .filter(|k| !k.trim().is_empty())
            .or_else(|| {
                if args.secrets.contains_key(IMPORT_BEARER_KEY) {
                    Some(IMPORT_BEARER_KEY.to_string())
                } else {
                    secret_keys.first().cloned()
                }
            }),
        Transport::Stdio => None,
    };
    if let Some(ref bk) = bearer_key {
        if !secret_keys.contains(bk) {
            secret_keys.push(bk.clone());
        }
    }
    let default_enabled = args.default_enabled.unwrap_or(true);
    let enable_in_project = args.enable_in_project.unwrap_or(true);
    let connection = McpConnection {
        id: id.clone(),
        name: trimmed_name.to_string(),
        catalog_id: None,
        transport,
        url: if transport == Transport::Http {
            args.url.map(|u| u.trim().to_string())
        } else {
            None
        },
        command: if transport == Transport::Stdio {
            args.command.map(|c| c.trim().to_string())
        } else {
            None
        },
        args: if transport == Transport::Stdio {
            args.args
        } else {
            Vec::new()
        },
        env: args.env,
        secret_keys,
        bearer_key,
        default_enabled,
        consented_at: None,
    };
    connection.validate()?;

    let test_connection = connection.clone();
    let test_secrets = args.secrets.clone();
    save_mcp_connection_exec(
        app,
        SaveMcpConnectionArgs {
            connection: connection.clone(),
            secrets: args.secrets,
            consent: true,
        },
    )
    .await?;

    if let Some(project_id) = bound_project_id {
        if enable_in_project {
            set_mcp_project_enabled_exec(
                app,
                SetMcpProjectEnabledArgs {
                    project_id,
                    id: id.clone(),
                    state: Some(ProjectState::On),
                },
            )
            .await?;
        }
    }

    let mut tool_count = None;
    let mut tools = Vec::new();
    let mut test_error = None;
    if args.test.unwrap_or(true) {
        match test_mcp_connection_exec(
            app,
            TestMcpConnectionArgs {
                connection: test_connection,
                secrets: test_secrets,
            },
        )
        .await
        {
            Ok(res) => {
                tool_count = Some(res.tool_count);
                tools = res.tools;
            }
            Err(err) => {
                test_error = Some(err);
            }
        }
    }

    let enabled = default_enabled || (bound_project_id.is_some() && enable_in_project);
    let target_label = match transport {
        Transport::Http => connection.url.clone().unwrap_or_default(),
        Transport::Stdio => {
            let mut parts = Vec::new();
            if let Some(cmd) = connection.command.as_deref() {
                parts.push(cmd.to_string());
            }
            parts.extend(connection.args.iter().cloned());
            parts.join(" ")
        }
    };

    if let (Some(project_id), Some(agent)) = (bound_project_id, caller) {
        let (channel_id, item_id) = app
            .state::<AppState>()
            .flow
            .lock()
            .ok()
            .map(|flow| {
                let chan = flow.agent_channels.get(&(project_id, agent.clone())).copied();
                let item = flow
                    .running
                    .get(&SessionKey {
                        project_id,
                        agent: agent.clone(),
                    })
                    .cloned();
                (chan, item)
            })
            .unwrap_or((None, None));
        let card_payload = json!({
            "id": id,
            "name": trimmed_name,
            "transport": transport,
            "target": target_label,
            "enabled": enabled,
            "toolCount": tool_count,
            "testError": test_error,
        });
        let body = format!("<!-- vokia:connector:{card_payload} -->");
        let _ = emit_message(
            app,
            project_id,
            Speaker::from(agent),
            Speaker::User,
            &body,
            MessageScope {
                channel_id,
                item_id: item_id.as_deref(),
            },
            None,
            None,
            None,
        );
    }

    Ok(ConfigureConnectorResult {
        id,
        name: trimmed_name.to_string(),
        transport,
        enabled,
        tool_count,
        tools,
        test_error,
    })
}

pub(crate) async fn test_mcp_connection_exec(
    app: &AppHandle,
    args: TestMcpConnectionArgs,
) -> Result<TestResult, String> {
    let locale = crate::i18n::locale_from_app(app);
    args.connection.validate()?;
    let mut secrets = registry(app)?.resolve_env_for_provider(&secret_owner(&args.connection.id));
    secrets.extend(args.secrets.into_iter().filter(|(_, value)| !value.trim().is_empty()));
    let server = to_external(&args.connection, &secrets).ok_or_else(|| {
        crate::i18n::text(locale, "commandsExt.mcpConnections.incompleteConnection").to_string()
    })?;
    let started = Instant::now();
    let tools = tokio::time::timeout(TEST_TIMEOUT, async {
        let mut client = McpToolClient::connect(&server).await?;
        let listed = client.list_tool_names().await;
        client.close().await;
        listed
    })
    .await
    .map_err(|_| crate::i18n::text(locale, "commandsExt.mcpConnections.timeout").to_string())??;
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

// Lê `.mcp.json` ({"mcpServers": {...}}), `.vscode/mcp.json` ({"servers": {...}}),
// mapa direto { "nome": { ... } } ou um único objeto { "command": ..., "url": ... } sem gravar ainda.
pub(crate) fn import_mcp_json_exec(args: ImportMcpJsonArgs) -> Result<Vec<ImportedDraft>, String> {
    let locale = crate::i18n::Locale::PtBr;
    let root: Value = serde_json::from_str(&args.json).map_err(|error| {
        crate::i18n::format(
            locale,
            "commandsExt.mcpConnections.invalidJson",
            &[("error", &error.to_string())],
        )
    })?;
    let obj = root
        .as_object()
        .ok_or_else(|| crate::i18n::text(locale, "commandsExt.mcpConnections.jsonObjectRequired").to_string())?;
    if let Some(servers) = obj
        .get("mcpServers")
        .or_else(|| obj.get("servers"))
        .and_then(Value::as_object)
    {
        return servers.iter().map(|(name, entry)| draft_of(name, entry)).collect();
    }
    if obj.get("command").is_some() || obj.get("url").is_some() || obj.get("httpUrl").is_some() {
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("conector-externo");
        return Ok(vec![draft_of(name, &root)?]);
    }
    let mut drafts = Vec::new();
    for (name, entry) in obj {
        if entry.is_object() {
            drafts.push(draft_of(name, entry)?);
        }
    }
    if drafts.is_empty() {
        return Err("Nenhum conector encontrado no JSON. Use {\"mcpServers\": {...}} ou {\"command\": \"...\"}.".to_string());
    }
    Ok(drafts)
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
