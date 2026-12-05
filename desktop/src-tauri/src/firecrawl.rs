use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{Db, DbError, DbState, SETTING_FIRECRAWL};
use crate::mcp::{ExternalMcpServer, StdioMcpServerConfig};
use crate::permissions::PermissionLevel;
use crate::silent_process::resolve_direct_executable;

mod parse;

pub use parse::{file_path_argument, parse_file, resolve_project_file, PARSE_TOOL};

pub const SERVER_NAME: &str = "firecrawl";
// Sem chave o endpoint hospedado expõe só scrape, search e parse, com cota mensal gratuita.
const HOSTED_URL: &str = "https://mcp.firecrawl.dev/v2/mcp";
const CLOUD_API_URL: &str = "https://api.firecrawl.dev";
const LOCAL_PORT: u16 = 3002;
const LOCAL_PROBE_TIMEOUT: Duration = Duration::from_millis(250);
const NPX: &str = "npx";
const MCP_PACKAGE_ARGS: [&str; 2] = ["-y", "firecrawl-mcp"];
const API_URL_ENV: &str = "FIRECRAWL_API_URL";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirecrawlConsent {
    #[default]
    Pending,
    Granted,
    Declined,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirecrawlSettings {
    #[serde(default)]
    pub consent: FirecrawlConsent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
}

impl FirecrawlSettings {
    pub fn api_key(&self) -> Option<&str> {
        self.api_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FirecrawlBackend {
    ApiKey,
    Local,
    Keyless,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirecrawlStatus {
    pub consent: FirecrawlConsent,
    pub backend: FirecrawlBackend,
    pub has_api_key: bool,
    pub local_available: bool,
    pub npx_available: bool,
}

// JSON inválido ou ausente volta ao padrão: consentimento pendente, sem chave.
pub fn load_settings(db: &Db) -> FirecrawlSettings {
    db.load_settings()
        .ok()
        .and_then(|settings| settings.get(SETTING_FIRECRAWL).cloned())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_settings(db: &Db, settings: &FirecrawlSettings) -> Result<(), DbError> {
    let raw = serde_json::to_string(settings).map_err(|error| {
        DbError::InvalidSetting(SETTING_FIRECRAWL.to_string(), error.to_string())
    })?;
    db.save_setting(SETTING_FIRECRAWL, &raw)
}

pub fn status(settings: &FirecrawlSettings) -> FirecrawlStatus {
    let local_available = local_instance_running();
    let npx_available = which::which(NPX).is_ok();
    FirecrawlStatus {
        consent: settings.consent,
        backend: pick_backend(settings, local_available, npx_available),
        has_api_key: settings.api_key().is_some(),
        local_available,
        npx_available,
    }
}

pub fn resolve(settings: &FirecrawlSettings) -> (FirecrawlBackend, ExternalMcpServer) {
    let backend = status(settings).backend;
    let server = match backend {
        FirecrawlBackend::ApiKey => hosted(settings.api_key().map(str::to_string)),
        FirecrawlBackend::Local => local(),
        FirecrawlBackend::Keyless => hosted(None),
    };
    (backend, server)
}

// Base da API REST: o Firecrawl Local responde no mesmo formato da nuvem.
pub fn api_base(backend: FirecrawlBackend) -> String {
    match backend {
        FirecrawlBackend::Local => local_api_url(),
        FirecrawlBackend::ApiKey | FirecrawlBackend::Keyless => CLOUD_API_URL.to_string(),
    }
}

// Projeto em "Somente leitura" não sai para a rede, igual à pesquisa web.
pub fn is_network_restricted(db: &Db, project_id: i64) -> bool {
    db.project(project_id)
        .is_ok_and(|project| project.permission_level == PermissionLevel::Leitura)
}

// Servidor entregue à CLI do agente; só existe depois do consentimento do usuário.
pub fn session_server(app: &AppHandle, project_id: i64) -> Option<ExternalMcpServer> {
    let state = app.state::<DbState>();
    let db = state.db()?;
    let settings = load_settings(db);
    if settings.consent != FirecrawlConsent::Granted || is_network_restricted(db, project_id) {
        return None;
    }
    Some(resolve(&settings).1)
}

// O agente só fica sabendo do Firecrawl enquanto o usuário não o recusou.
pub fn is_offered(app: &AppHandle, project_id: i64) -> bool {
    let state = app.state::<DbState>();
    state.db().is_some_and(|db| {
        load_settings(db).consent != FirecrawlConsent::Declined
            && !is_network_restricted(db, project_id)
    })
}

fn pick_backend(
    settings: &FirecrawlSettings,
    local_available: bool,
    npx_available: bool,
) -> FirecrawlBackend {
    if settings.api_key().is_some() {
        FirecrawlBackend::ApiKey
    } else if local_available && npx_available {
        FirecrawlBackend::Local
    } else {
        FirecrawlBackend::Keyless
    }
}

fn local_instance_running() -> bool {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, LOCAL_PORT));
    TcpStream::connect_timeout(&address, LOCAL_PROBE_TIMEOUT).is_ok()
}

fn local_api_url() -> String {
    format!("http://{}:{LOCAL_PORT}", Ipv4Addr::LOCALHOST)
}

fn hosted(bearer_token: Option<String>) -> ExternalMcpServer {
    ExternalMcpServer::Http {
        name: SERVER_NAME.to_string(),
        url: HOSTED_URL.to_string(),
        bearer_token,
    }
}

// O npx é resolvido aqui porque Claude e Codex não atravessam shims `.cmd` no Windows.
fn local() -> ExternalMcpServer {
    let npx = resolve_direct_executable(Path::new(NPX));
    let args = npx
        .prefix_args
        .into_iter()
        .chain(MCP_PACKAGE_ARGS.iter().map(|arg| arg.to_string()))
        .collect();
    ExternalMcpServer::Stdio(StdioMcpServerConfig {
        name: SERVER_NAME.to_string(),
        command: npx.program.to_string_lossy().into_owned(),
        args,
        env: BTreeMap::from([(API_URL_ENV.to_string(), local_api_url())]),
        cwd: None,
    })
}
