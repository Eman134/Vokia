use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::i18n::Locale;
use crate::db::{Db, DbState, SETTING_MCP_CONNECTIONS};
use crate::provider_env::{validate_env_var_name, ProviderEnvRegistry};
use crate::silent_process::resolve_direct_executable;

use super::catalog::{self, Transport};
use super::{ExternalMcpServer, StdioMcpServerConfig, SERVER_NAME};

const MAX_ID_LEN: usize = 40;
const SECRET_OWNER_PREFIX: &str = "mcp:";
const RESERVED_IDS: [&str; 2] = [SERVER_NAME, crate::firecrawl::SERVER_NAME];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectState {
    On,
    Off,
}

// Servidor MCP de terceiros conectado pelo usuário. Segredos ficam no cofre (`secret_owner`); aqui só os nomes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpConnection {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub catalog_id: Option<String>,
    pub transport: Transport,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub secret_keys: Vec<String>,
    // Segredo enviado como token Bearer (só http).
    #[serde(default)]
    pub bearer_key: Option<String>,
    #[serde(default)]
    pub default_enabled: bool,
    // Só existe depois que a pessoa confirmou o comando ou a URL exatos; editar um dos dois zera.
    #[serde(default)]
    pub consented_at: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct McpConnectionsConfig {
    pub servers: Vec<McpConnection>,
    // Ajuste por projeto (chave: id do projeto); servidor sem ajuste herda `default_enabled`.
    pub projects: HashMap<String, HashMap<String, ProjectState>>,
}

pub fn secret_owner(id: &str) -> String {
    format!("{SECRET_OWNER_PREFIX}{id}")
}

impl McpConnection {
    pub fn validate(&self) -> Result<(), String> {
        validate_id(&self.id)?;
        if self.name.trim().is_empty() {
            return Err("Informe o nome da conexão.".to_string());
        }
        match self.transport {
            Transport::Http => {
                let url = self.url.as_deref().map(str::trim).unwrap_or_default();
                if !(url.starts_with("https://") || url.starts_with("http://")) {
                    return Err("A URL do servidor precisa começar com http:// ou https://.".to_string());
                }
            }
            Transport::Stdio => {
                if self.command.as_deref().map(str::trim).unwrap_or_default().is_empty() {
                    return Err("Informe o comando do servidor.".to_string());
                }
            }
        }
        for key in self.env.keys().chain(&self.secret_keys) {
            validate_env_var_name(Locale::PtBr, key)?;
        }
        if let Some(bearer) = &self.bearer_key {
            if self.transport != Transport::Http || !self.secret_keys.contains(bearer) {
                return Err("O token Bearer precisa ser um dos segredos de um servidor http.".to_string());
            }
        }
        Ok(())
    }

    // Só o que o catálogo marca como local, sem edição do comando, fica disponível em projeto sem rede.
    pub fn is_local(&self) -> bool {
        let Some(entry) = self.catalog_id.as_deref().and_then(catalog::find) else {
            return false;
        };
        entry.local
            && self.command.as_deref() == entry.command
            && self.url.as_deref() == entry.url
            && self.args.starts_with(&entry.args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
    }

    // Mudar o que será executado ou o destino dos dados invalida o consentimento dado antes.
    pub fn same_target(&self, other: &McpConnection) -> bool {
        self.transport == other.transport
            && self.url == other.url
            && self.command == other.command
            && self.args == other.args
            && self.env == other.env
    }
}

fn validate_id(id: &str) -> Result<(), String> {
    let valid = !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !valid {
        return Err(format!(
            "O id da conexão usa só letras minúsculas, números, - e _ (até {MAX_ID_LEN} caracteres)."
        ));
    }
    if RESERVED_IDS.contains(&id) {
        return Err(format!("O nome \"{id}\" é reservado."));
    }
    Ok(())
}

impl McpConnectionsConfig {
    pub fn load(db: &Db) -> Self {
        db.load_settings()
            .ok()
            .and_then(|settings| settings.get(SETTING_MCP_CONNECTIONS).cloned())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, db: &Db) -> Result<(), String> {
        let raw = serde_json::to_string(self).map_err(|error| error.to_string())?;
        db.save_setting(SETTING_MCP_CONNECTIONS, &raw).map_err(|error| error.to_string())
    }

    pub fn find(&self, id: &str) -> Option<&McpConnection> {
        self.servers.iter().find(|server| server.id == id)
    }

    pub fn enabled_in(&self, project_id: i64, server: &McpConnection) -> bool {
        match self.projects.get(&project_id.to_string()).and_then(|states| states.get(&server.id)) {
            Some(ProjectState::On) => true,
            Some(ProjectState::Off) => false,
            None => server.default_enabled,
        }
    }

    // Insere ou atualiza; devolve o consentimento herdado se o alvo não mudou.
    pub fn upsert(&mut self, mut connection: McpConnection) -> Result<McpConnection, String> {
        connection.validate()?;
        match self.servers.iter_mut().find(|server| server.id == connection.id) {
            Some(existing) => {
                if connection.consented_at.is_none() && existing.same_target(&connection) {
                    connection.consented_at = existing.consented_at;
                }
                *existing = connection.clone();
            }
            None => self.servers.push(connection.clone()),
        }
        Ok(connection)
    }

    pub fn remove(&mut self, id: &str) -> Option<McpConnection> {
        let position = self.servers.iter().position(|server| server.id == id)?;
        for states in self.projects.values_mut() {
            states.remove(id);
        }
        Some(self.servers.remove(position))
    }

    pub fn set_project_state(&mut self, project_id: i64, id: &str, state: Option<ProjectState>) -> Result<(), String> {
        if self.find(id).is_none() {
            return Err(format!("Conexão \"{id}\" não existe."));
        }
        let states = self.projects.entry(project_id.to_string()).or_default();
        match state {
            Some(state) => states.insert(id.to_string(), state),
            None => states.remove(id),
        };
        Ok(())
    }
}

// Servidor pronto para a CLI, com os segredos resolvidos do cofre.
pub fn to_external(connection: &McpConnection, secrets: &BTreeMap<String, String>) -> Option<ExternalMcpServer> {
    match connection.transport {
        Transport::Http => Some(ExternalMcpServer::Http {
            name: connection.id.clone(),
            url: connection.url.clone()?,
            bearer_token: connection.bearer_key.as_ref().and_then(|key| secrets.get(key).cloned()),
        }),
        Transport::Stdio => {
            let resolved = resolve_direct_executable(Path::new(connection.command.as_deref()?));
            let mut env = connection.env.clone();
            env.extend(secrets.iter().filter(|(key, _)| connection.secret_keys.contains(key)).map(|(k, v)| (k.clone(), v.clone())));
            Some(ExternalMcpServer::Stdio(StdioMcpServerConfig {
                name: connection.id.clone(),
                command: resolved.program.to_string_lossy().into_owned(),
                args: resolved.prefix_args.into_iter().chain(connection.args.iter().cloned()).collect(),
                env,
                cwd: None,
            }))
        }
    }
}

// Conexões que valem neste projeto: consentidas, ligadas (padrão ou ajuste do projeto) e, em projeto sem rede, só as locais.
pub fn session_servers(app: &AppHandle, project_id: i64) -> Vec<ExternalMcpServer> {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else { return Vec::new() };
    let config = McpConnectionsConfig::load(db);
    let restricted = crate::firecrawl::is_network_restricted(db, project_id);
    let registry = app.try_state::<ProviderEnvRegistry>();
    config
        .servers
        .iter()
        .filter(|server| server.consented_at.is_some() && config.enabled_in(project_id, server))
        .filter(|server| !restricted || server.is_local())
        .filter_map(|server| {
            let secrets = registry
                .as_ref()
                .map(|registry| registry.resolve_env_for_provider(&secret_owner(&server.id)))
                .unwrap_or_default();
            to_external(server, &secrets)
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/mcp_connections_tests.rs"]
mod tests;
