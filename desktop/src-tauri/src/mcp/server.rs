use std::fs;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use axum::body::{to_bytes, Body};
use axum::extract::State;
use axum::http::header::{AUTHORIZATION, HOST, ORIGIN};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{json, Value};
use tauri::AppHandle;
use tokio::net::TcpListener;

use super::protocol::{body_too_large, handle, Reply};
use super::registry::{random_hex, Binding, RandomnessUnavailable, Sessions, Token, ToolRegistry};
use super::slot::ExchangeSlot;
use super::tools::{self, ToolScope};
use super::{ExternalMcpServer, McpError, SERVER_NAME};

const MCP_PATH: &str = "/mcp";
const TOOL_NAMESPACE: &str = "mcp";
const CONFIG_NAME_BYTES: usize = 16;
const BEARER_PREFIX: &str = "Bearer ";
const MEGABYTE: usize = 1024 * 1024;
// Um protótipo ou plano grande cabe inteiro numa chamada de ferramenta.
pub(super) const MAX_BODY_BYTES: usize = 4 * MEGABYTE;
const BIND_TIMEOUT: Duration = Duration::from_secs(5);

struct Shared {
    port: u16,
    sessions: Sessions,
    tools: ToolRegistry,
    app: OnceLock<AppHandle>,
}

#[derive(Clone)]
pub struct McpServer {
    shared: Arc<Shared>,
}

pub struct McpConfigFile {
    path: PathBuf,
    allowed_tools: Vec<String>,
}

impl McpConfigFile {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn allowed_tools(&self) -> &[String] {
        &self.allowed_tools
    }
}

// Vive tanto quanto a sessão da CLI: ao cair, revoga o token e apaga o arquivo que o contém.
pub struct McpSession {
    shared: Arc<Shared>,
    token: Token,
    url: String,
    config: Option<McpConfigFile>,
    slot: ExchangeSlot,
    scope: ToolScope,
    has_shell: bool,
    external: Vec<ExternalMcpServer>,
}

impl McpSession {
    pub fn config(&self) -> Option<&McpConfigFile> {
        self.config.as_ref()
    }

    pub(crate) fn url(&self) -> &str {
        &self.url
    }

    pub(crate) fn token(&self) -> &str {
        self.token.as_str()
    }

    pub(crate) fn locale(&self) -> crate::i18n::Locale {
        self.shared.app.get().map(crate::i18n::locale_from_app).unwrap_or_default()
    }

    // Para a CLI que mostra ao modelo só o nome das ferramentas MCP e o faz ler o schema de cada uma num arquivo.
    pub(crate) fn frequent_schemas(&self) -> Option<String> {
        let locale = self.locale();
        let definitions = self.shared.tools.definitions_for(self.scope, self.has_shell, locale);
        tools::frequent_schemas(&definitions, locale)
    }

    pub fn slot(&self) -> &ExchangeSlot {
        &self.slot
    }

    pub fn external_servers(&self) -> &[ExternalMcpServer] {
        &self.external
    }

    // Servidores de terceiros entram no mesmo arquivo da CLI e têm todas as ferramentas liberadas.
    pub fn attach_external(&mut self, servers: Vec<ExternalMcpServer>) -> Result<(), McpError> {
        if servers.is_empty() {
            return Ok(());
        }
        if let Some(config) = &mut self.config {
            config.allowed_tools.extend(
                servers
                    .iter()
                    .map(|server| format!("{TOOL_NAMESPACE}__{}", server.name())),
            );
        }
        self.external = servers;
        let url = self.url.clone();
        self.write_config(&url)
    }
}

impl Drop for McpSession {
    fn drop(&mut self) {
        self.shared.sessions.revoke(&self.token);
        // O arquivo pode nunca ter sido gravado (sessão headless ou falha no meio); ausente é o resultado desejado.
        if let Some(config) = &self.config {
            let _ = fs::remove_file(&config.path);
        }
    }
}

impl McpServer {
    pub async fn start() -> Result<McpServer, McpError> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
        let listener = tokio::time::timeout(BIND_TIMEOUT, TcpListener::bind(address))
            .await
            .map_err(|_| McpError::BindTimeout)?
            .map_err(McpError::Bind)?;
        let port = listener.local_addr().map_err(McpError::Bind)?.port();
        let shared = Arc::new(Shared {
            port,
            sessions: Sessions::default(),
            tools: ToolRegistry::default(),
            app: OnceLock::new(),
        });
        let router = Router::new()
            .route(MCP_PATH, post(post_mcp))
            .with_state(shared.clone());
        tauri::async_runtime::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        Ok(McpServer { shared })
    }

    // As ferramentas precisam do app (banco e eventos); sem isto o servidor responde com a lista vazia.
    pub fn attach(&self, app: AppHandle) {
        if self.shared.app.set(app).is_ok() {
            self.shared.tools.install(tools::definitions);
        }
    }

    #[cfg(test)]
    pub fn install_test_tools(&self) {
        self.shared.tools.install(tools::definitions);
    }

    #[cfg_attr(not(test), allow(dead_code))] // usado só nos testes
    pub fn register(&self, binding: Binding) -> Result<Token, RandomnessUnavailable> {
        self.shared.sessions.register(binding)
    }

    #[cfg_attr(not(test), allow(dead_code))] // usado só nos testes
    pub fn revoke(&self, token: &Token) {
        self.shared.sessions.revoke(token);
    }

    pub fn url(&self) -> String {
        format!("http://{}{MCP_PATH}", self.shared.host())
    }

    pub fn tool_names(&self, scope: ToolScope, shell: bool) -> Vec<String> {
        self.shared
            .tools
            .names(scope, shell)
            .map(|name| format!("{TOOL_NAMESPACE}__{SERVER_NAME}__{name}"))
            .collect()
    }

    pub fn open_session(&self, dir: &Path, binding: Binding) -> Result<McpSession, McpError> {
        let file_name = random_hex(CONFIG_NAME_BYTES).map_err(McpError::Randomness)?;
        let slot = binding.slot.clone();
        let (scope, has_shell) = (binding.scope, binding.shell.is_some());
        let allowed_tools = self.tool_names(scope, has_shell);
        let token = self
            .shared
            .sessions
            .register(binding)
            .map_err(McpError::Randomness)?;
        let url = self.url();
        let config = McpConfigFile {
            path: dir.join(format!("{file_name}.json")),
            allowed_tools,
        };
        let session = McpSession {
            shared: self.shared.clone(),
            url: url.clone(),
            config: Some(config),
            token,
            slot,
            scope,
            has_shell,
            external: Vec::new(),
        };
        session.write_config(&url)?;
        Ok(session)
    }

    pub fn open_headless(&self, binding: Binding) -> Result<McpSession, McpError> {
        let slot = binding.slot.clone();
        let (scope, has_shell) = (binding.scope, binding.shell.is_some());
        let token = self
            .shared
            .sessions
            .register(binding)
            .map_err(McpError::Randomness)?;
        Ok(McpSession {
            shared: self.shared.clone(),
            token,
            url: self.url(),
            config: None,
            slot,
            scope,
            has_shell,
            external: Vec::new(),
        })
    }
}

impl McpSession {
    fn write_config(&self, url: &str) -> Result<(), McpError> {
        let Some(config_file) = &self.config else {
            return Ok(());
        };
        let mut servers = serde_json::Map::new();
        servers.insert(
            SERVER_NAME.to_string(),
            json!({
                "type": "http",
                "url": url,
                "headers": { "Authorization": format!("{BEARER_PREFIX}{}", self.token.as_str()) },
            }),
        );
        for server in &self.external {
            servers.insert(server.name().to_string(), claude_server_entry(server));
        }
        let config = json!({ "mcpServers": servers });
        if let Some(dir) = config_file.path.parent() {
            fs::create_dir_all(dir).map_err(McpError::ConfigFile)?;
        }
        write_private_file(&config_file.path, config.to_string().as_bytes())
            .map_err(McpError::ConfigFile)
    }
}

fn write_private_file(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(bytes)
    }
    #[cfg(not(unix))]
    {
        fs::write(path, bytes)
    }
}

fn claude_server_entry(server: &ExternalMcpServer) -> Value {
    match server {
        ExternalMcpServer::Http {
            url, bearer_token, ..
        } => {
            let mut entry = json!({ "type": "http", "url": url });
            if let Some(token) = bearer_token {
                entry["headers"] = json!({ "Authorization": format!("{BEARER_PREFIX}{token}") });
            }
            entry
        }
        ExternalMcpServer::Stdio(config) => json!({
            "type": "stdio",
            "command": config.command,
            "args": config.args,
            "env": config.env,
        }),
    }
}

impl Shared {
    fn host(&self) -> String {
        format!("{}:{}", Ipv4Addr::LOCALHOST, self.port)
    }

    // Host fixo protege de DNS rebinding; Origin só existe em requisição de navegador.
    fn authorize(&self, headers: &HeaderMap) -> Result<Binding, StatusCode> {
        let host_matches = headers
            .get(HOST)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|host| host == self.host());
        if !host_matches || headers.contains_key(ORIGIN) {
            return Err(StatusCode::FORBIDDEN);
        }
        let token = headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix(BEARER_PREFIX));
        token
            .and_then(|token| self.sessions.find(token))
            .ok_or(StatusCode::UNAUTHORIZED)
    }
}

async fn post_mcp(State(shared): State<Arc<Shared>>, headers: HeaderMap, body: Body) -> Response {
    let binding = match shared.authorize(&headers) {
        Ok(binding) => binding,
        Err(status) => return status.into_response(),
    };
    let Ok(bytes) = to_bytes(body, MAX_BODY_BYTES).await else {
        let locale = shared.app.get().map(crate::i18n::locale_from_app).unwrap_or_default();
        let body = body_too_large(locale, MAX_BODY_BYTES / MEGABYTE);
        return (StatusCode::PAYLOAD_TOO_LARGE, Json(body)).into_response();
    };
    match handle(&bytes, &shared.tools, &binding, shared.app.get()).await {
        Reply::Json(value) => Json(value).into_response(),
        Reply::Accepted => StatusCode::ACCEPTED.into_response(),
    }
}
