use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Manager};

use super::connections::{
    save_mcp_connection_exec, set_mcp_project_enabled_exec, SaveMcpConnectionArgs,
    SetMcpProjectEnabledArgs,
};
use super::import::IMPORT_BEARER_KEY;
use super::probe::{test_mcp_connection_exec, TestMcpConnectionArgs};
use super::slug::slug;
use crate::agents::Agent;
use crate::commands::ephemeral::post_agent_message;
use crate::db::DbState;
use crate::events::Speaker;
use crate::i18n::{self, locale_from_app, Locale};
use crate::mcp::catalog::Transport;
use crate::mcp::connections::{McpConnection, ProjectState};
use crate::orchestrator::{emit_message, MessageScope};
use crate::session_key::SessionKey;
use crate::state::AppState;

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

fn connector_id(
    locale: Locale,
    args: &ConfigureConnectorArgs,
    name: &str,
) -> Result<String, String> {
    let id = match args.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(explicit) => slug(explicit),
        None => slug(name),
    };
    if id.is_empty() {
        return Err(i18n::text(locale, "commandsExt.mcpConnections.invalidId").to_string());
    }
    Ok(id)
}

fn transport_of(args: &ConfigureConnectorArgs) -> Transport {
    args.transport.unwrap_or_else(|| {
        if args.url.as_deref().is_some_and(|u| !u.trim().is_empty()) {
            Transport::Http
        } else {
            Transport::Stdio
        }
    })
}

// Só conectores HTTP levam bearer: a chave pedida, senão `TOKEN`, senão o primeiro segredo.
fn bearer_key_of(
    transport: Transport,
    args: &mut ConfigureConnectorArgs,
    secret_keys: &[String],
) -> Option<String> {
    if transport == Transport::Stdio {
        return None;
    }
    args.bearer_key
        .take()
        .filter(|k| !k.trim().is_empty())
        .or_else(|| {
            if args.secrets.contains_key(IMPORT_BEARER_KEY) {
                Some(IMPORT_BEARER_KEY.to_string())
            } else {
                secret_keys.first().cloned()
            }
        })
}

fn build_connection(id: &str, name: &str, mut args: ConfigureConnectorArgs) -> McpConnection {
    let transport = transport_of(&args);
    let mut secret_keys: Vec<String> = args.secrets.keys().cloned().collect();
    let bearer_key = bearer_key_of(transport, &mut args, &secret_keys);
    if let Some(key) = bearer_key.as_ref().filter(|key| !secret_keys.contains(key)) {
        secret_keys.push(key.clone());
    }
    let is_http = transport == Transport::Http;
    McpConnection {
        id: id.to_string(),
        name: name.to_string(),
        catalog_id: None,
        transport,
        url: if is_http {
            args.url.map(|u| u.trim().to_string())
        } else {
            None
        },
        command: if is_http {
            None
        } else {
            args.command.map(|c| c.trim().to_string())
        },
        args: if is_http { Vec::new() } else { args.args },
        env: args.env,
        secret_keys,
        bearer_key,
        default_enabled: args.default_enabled.unwrap_or(true),
        consented_at: None,
    }
}

fn sanitize_url_for_label(raw: &str) -> String {
    let Ok(mut parsed) = url::Url::parse(raw) else {
        return raw
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .to_string();
    };
    let _ = parsed.set_username("");
    let _ = parsed.set_password(None);
    parsed.set_query(None);
    parsed.set_fragment(None);
    parsed.to_string()
}

fn is_sensitive_flag(flag: &str) -> bool {
    let lower = flag.to_ascii_lowercase();
    ["token", "key", "secret", "password", "auth", "bearer"]
        .iter()
        .any(|needle| lower.contains(needle))
}

fn redact_args_for_label(args: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut redact_next = false;
    for arg in args {
        if redact_next {
            out.push("[redacted]".to_string());
            redact_next = false;
            continue;
        }
        if let Some((flag, _)) = arg.split_once('=') {
            if is_sensitive_flag(flag) {
                out.push(format!("{flag}=[redacted]"));
                continue;
            }
        } else if arg.starts_with('-') && is_sensitive_flag(arg) {
            out.push(arg.clone());
            redact_next = true;
            continue;
        }
        out.push(arg.clone());
    }
    out
}

fn target_label(connection: &McpConnection) -> String {
    match connection.transport {
        Transport::Http => connection
            .url
            .as_deref()
            .map(sanitize_url_for_label)
            .unwrap_or_default(),
        Transport::Stdio => connection
            .command
            .iter()
            .cloned()
            .chain(redact_args_for_label(&connection.args))
            .collect::<Vec<_>>()
            .join(" "),
    }
}

// O cartão do conector aparece onde o agente que o configurou trabalha: thread avulsa (mesmo sem projeto), canal ou card.
fn announce_connector_card(
    app: &AppHandle,
    project_id: Option<i64>,
    room_id: Option<&str>,
    agent: Agent,
    card: serde_json::Value,
) {
    let body = format!("<!-- vokia:connector:{card} -->");
    if let Some(room_id) = room_id {
        if let Some(db) = app.state::<DbState>().db() {
            let _ = post_agent_message(app, db, room_id, &agent, &body);
        }
        return;
    }
    let Some(project_id) = project_id else {
        return;
    };
    let (channel_id, item_id) = app
        .state::<AppState>()
        .flow
        .lock()
        .ok()
        .map(|flow| {
            let item = flow
                .running
                .get(&SessionKey {
                    project_id,
                    agent: agent.clone(),
                })
                .cloned();
            (flow.agent_channel_of(project_id, &agent, item.as_deref()), item)
        })
        .unwrap_or((None, None));
    let scope = MessageScope {
        channel_id,
        item_id: item_id.as_deref(),
    };
    let _ = emit_message(
        app,
        project_id,
        Speaker::from(agent),
        Speaker::User,
        &body,
        scope,
        None,
        None,
        None,
    );
}

pub(crate) async fn configure_connector_exec(
    app: &AppHandle,
    caller: Option<Agent>,
    bound_project_id: Option<i64>,
    room_id: Option<&str>,
    args: ConfigureConnectorArgs,
) -> Result<ConfigureConnectorResult, String> {
    let locale = locale_from_app(app);
    let name = args.name.trim().to_string();
    if name.is_empty() {
        return Err(i18n::text(locale, "commandsExt.mcpConnections.nameRequired").to_string());
    }
    let id = connector_id(locale, &args, &name)?;
    let enable_in_project = args.enable_in_project.unwrap_or(true);
    let run_test = args.test.unwrap_or(true);
    let secrets = args.secrets.clone();
    let connection = build_connection(&id, &name, args);
    connection.validate()?;

    save_mcp_connection_exec(
        app,
        SaveMcpConnectionArgs {
            connection: connection.clone(),
            secrets: secrets.clone(),
            consent: true,
        },
    )
    .await?;
    if let Some(project_id) = bound_project_id.filter(|_| enable_in_project) {
        let enable = SetMcpProjectEnabledArgs {
            project_id,
            id: id.clone(),
            state: Some(ProjectState::On),
        };
        set_mcp_project_enabled_exec(app, enable).await?;
    }

    let (mut tool_count, mut tools, mut test_error) = (None, Vec::new(), None);
    if run_test {
        match test_mcp_connection_exec(
            app,
            TestMcpConnectionArgs {
                connection: connection.clone(),
                secrets,
            },
        )
        .await
        {
            Ok(result) => {
                tool_count = Some(result.tool_count);
                tools = result.tools;
            }
            Err(error) => test_error = Some(error),
        }
    }

    let enabled = connection.default_enabled || (bound_project_id.is_some() && enable_in_project);
    if let Some(agent) = caller {
        let card = json!({
            "id": id,
            "name": name,
            "transport": connection.transport,
            "target": target_label(&connection),
            "enabled": enabled,
            "toolCount": tool_count,
            "testError": test_error,
        });
        announce_connector_card(app, bound_project_id, room_id, agent, card);
    }

    Ok(ConfigureConnectorResult {
        id,
        name,
        transport: connection.transport,
        enabled,
        tool_count,
        tools,
        test_error,
    })
}
