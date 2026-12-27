use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::AppHandle;

use super::slug::slug;
use crate::i18n::{self, locale_from_app, Locale};
use crate::mcp::catalog::Transport;
use crate::mcp::connections::McpConnection;

pub(super) const IMPORT_BEARER_KEY: &str = "TOKEN";
const SECRET_NAME_HINTS: [&str; 5] = ["TOKEN", "KEY", "SECRET", "PASSWORD", "AUTH"];
const BEARER_PREFIX: &str = "Bearer ";
// Nome técnico (vira o id do conector), não texto de interface.
const DEFAULT_IMPORTED_NAME: &str = "conector-externo";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportMcpJsonArgs {
    pub json: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportedDraft {
    pub(crate) connection: McpConnection,
    pub(crate) secrets: BTreeMap<String, String>,
}

fn looks_secret(name: &str) -> bool {
    let upper = name.to_uppercase();
    SECRET_NAME_HINTS.iter().any(|hint| upper.contains(hint))
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn bearer_token(entry: &Value) -> Option<&str> {
    entry
        .get("headers")
        .and_then(Value::as_object)
        .and_then(|headers| {
            headers
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case("authorization"))
                .map(|(_, value)| value)
        })
        .and_then(Value::as_str)
        .and_then(|value| value.strip_prefix(BEARER_PREFIX))
}

fn draft_of(name: &str, entry: &Value) -> Result<ImportedDraft, String> {
    let url = entry
        .get("url")
        .or_else(|| entry.get("httpUrl"))
        .and_then(Value::as_str);
    let mut draft = McpConnection {
        id: slug(name),
        name: name.to_string(),
        catalog_id: None,
        transport: if url.is_some() {
            Transport::Http
        } else {
            Transport::Stdio
        },
        url: url.map(str::to_string),
        command: entry
            .get("command")
            .and_then(Value::as_str)
            .map(str::to_string),
        args: string_list(entry.get("args")),
        env: BTreeMap::new(),
        secret_keys: Vec::new(),
        bearer_key: None,
        default_enabled: false,
        consented_at: None,
    };
    let mut secrets = BTreeMap::new();
    for (key, value) in entry
        .get("env")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let text = value.as_str().unwrap_or_default().to_string();
        if looks_secret(key) {
            draft.secret_keys.push(key.clone());
            secrets.insert(key.clone(), text);
        } else {
            draft.env.insert(key.clone(), text);
        }
    }
    if let Some(token) = bearer_token(entry) {
        if !draft.secret_keys.iter().any(|k| k == IMPORT_BEARER_KEY) {
            draft.secret_keys.push(IMPORT_BEARER_KEY.to_string());
        }
        draft.bearer_key = Some(IMPORT_BEARER_KEY.to_string());
        secrets.insert(IMPORT_BEARER_KEY.to_string(), token.to_string());
    }
    draft
        .validate()
        .map_err(|error| format!("{name}: {error}"))?;
    Ok(ImportedDraft {
        connection: draft,
        secrets,
    })
}

// Lê `.mcp.json` ({"mcpServers": {...}}), `.vscode/mcp.json` ({"servers": {...}}),
// mapa direto { "nome": { ... } } ou um único objeto { "command": ..., "url": ... } sem gravar ainda.
pub(crate) fn import_mcp_json_exec(
    locale: Locale,
    args: ImportMcpJsonArgs,
) -> Result<Vec<ImportedDraft>, String> {
    let root: Value = serde_json::from_str(&args.json).map_err(|error| {
        i18n::format(
            locale,
            "commandsExt.mcpConnections.invalidJson",
            &[("error", &error.to_string())],
        )
    })?;
    let obj = root.as_object().ok_or_else(|| {
        i18n::text(locale, "commandsExt.mcpConnections.jsonObjectRequired").to_string()
    })?;
    if let Some(servers) = obj
        .get("mcpServers")
        .or_else(|| obj.get("servers"))
        .and_then(Value::as_object)
    {
        return servers
            .iter()
            .map(|(name, entry)| draft_of(name, entry))
            .collect();
    }
    if ["command", "url", "httpUrl"]
        .iter()
        .any(|key| obj.get(*key).is_some())
    {
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(DEFAULT_IMPORTED_NAME);
        return Ok(vec![draft_of(name, &root)?]);
    }
    let drafts = obj
        .iter()
        .filter(|(_, entry)| entry.is_object())
        .map(|(name, entry)| draft_of(name, entry))
        .collect::<Result<Vec<_>, _>>()?;
    if drafts.is_empty() {
        return Err(i18n::text(locale, "commandsExt.mcpConnections.noConnectorsFound").to_string());
    }
    Ok(drafts)
}

#[tauri::command]
pub fn import_mcp_json(app: AppHandle, json: String) -> Result<Vec<ImportedDraft>, String> {
    import_mcp_json_exec(locale_from_app(&app), ImportMcpJsonArgs { json })
}
