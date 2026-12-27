use serde_json::{json, Value as Json};

use crate::claude::{Access, ProjectAccess};
use crate::mcp::{ExternalMcpServer, McpSession};
use crate::permissions::ExecutionMode;
use crate::providers::ProviderConfig;

pub struct ThreadParams<'a> {
    pub model: &'a str,
    pub role: &'a str,
    pub access: Access<'a>,
    pub provider: Option<&'a ProviderConfig>,
    pub mcp: Option<&'a McpSession>,
}

pub(super) fn sandbox_mode_for(access: Access<'_>) -> &'static str {
    match access {
        Access::TextOnly | Access::Isolated => "read-only",
        Access::Project(project) => match project.mode {
            ExecutionMode::Planning => "read-only",
            ExecutionMode::Manual | ExecutionMode::Auto => "workspace-write",
            ExecutionMode::Bypass => "danger-full-access",
        },
    }
}

// As mesmas pastas que `codex exec` recebe por `--add-dir`: anexos e pastas extras do agente.
fn writable_roots(project: ProjectAccess<'_>) -> Json {
    std::iter::once(project.attachments.to_string_lossy().into_owned())
        .chain(project.extra_dirs.iter().cloned())
        .collect()
}

// Vai em cada turno: a thread já carregada no servidor ignora o sandbox de abertura quando o modo de execução muda.
pub(super) fn sandbox_policy_for(project: ProjectAccess<'_>) -> Json {
    match project.mode {
        ExecutionMode::Planning => json!({ "type": "readOnly" }),
        ExecutionMode::Manual | ExecutionMode::Auto => json!({
            "type": "workspaceWrite",
            "writableRoots": writable_roots(project),
        }),
        ExecutionMode::Bypass => json!({ "type": "dangerFullAccess" }),
    }
}

pub(super) fn approval_policy_for(mode: ExecutionMode) -> &'static str {
    match mode {
        ExecutionMode::Bypass => "never",
        ExecutionMode::Planning | ExecutionMode::Manual | ExecutionMode::Auto => "on-request",
    }
}

pub(super) fn build_thread_common_params(
    params: &ThreadParams<'_>,
) -> serde_json::Map<String, Json> {
    let mut map = serde_json::Map::new();
    if !params.model.trim().is_empty() {
        map.insert("model".to_string(), json!(params.model));
    }
    map.insert(
        "sandbox".to_string(),
        json!(sandbox_mode_for(params.access)),
    );
    if !params.role.trim().is_empty() {
        map.insert("developerInstructions".to_string(), json!(params.role));
    }
    let mut config_obj = serde_json::Map::new();
    match params.access {
        Access::TextOnly | Access::Isolated => {
            map.insert("approvalPolicy".to_string(), json!("never"));
        }
        Access::Project(project) => {
            map.insert(
                "cwd".to_string(),
                json!(project.dir.to_string_lossy().as_ref()),
            );
            map.insert(
                "approvalPolicy".to_string(),
                json!(approval_policy_for(project.mode)),
            );
            if matches!(project.mode, ExecutionMode::Manual | ExecutionMode::Auto) {
                config_obj.insert(
                    "sandbox_workspace_write.writable_roots".to_string(),
                    writable_roots(project),
                );
            }
        }
    }
    if let Some(session) = params.mcp {
        config_obj.insert("mcp_servers.vokia.url".to_string(), json!(session.url()));
        config_obj.insert(
            "mcp_servers.vokia.http_headers".to_string(),
            json!({ "Authorization": format!("Bearer {}", session.token()) }),
        );
        config_obj.insert(
            "mcp_servers.vokia.tool_timeout_sec".to_string(),
            json!(crate::shell_runner::MCP_CLIENT_TOOL_TIMEOUT.as_secs()),
        );
        for server in session.external_servers() {
            config_obj.extend(super::super::codex::external_server_config(server));
            if let ExternalMcpServer::Http {
                name,
                bearer_token: Some(token),
                ..
            } = server
            {
                config_obj.insert(
                    format!("mcp_servers.{name}.http_headers"),
                    json!({ "Authorization": format!("Bearer {token}") }),
                );
            }
        }
    }
    if !config_obj.is_empty() {
        map.insert("config".to_string(), Json::Object(config_obj));
    }
    map
}

pub fn build_thread_start_params(params: &ThreadParams<'_>) -> Json {
    Json::Object(build_thread_common_params(params))
}

pub fn build_thread_resume_params(thread_id: &str, params: &ThreadParams<'_>) -> Json {
    let mut map = build_thread_common_params(params);
    // Ao retomar uma thread existente, o servidor já possui `developerInstructions` do `thread/start`.
    map.remove("developerInstructions");
    map.insert("threadId".to_string(), json!(thread_id));
    Json::Object(map)
}

pub(super) fn extract_thread_id(result: &Json) -> Option<String> {
    result
        .pointer("/thread/id")
        .or_else(|| result.get("threadId"))
        .or_else(|| result.get("thread_id"))
        .or_else(|| result.get("id"))
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub(super) fn extract_turn_id(result: &Json) -> Option<String> {
    result
        .pointer("/turn/id")
        .or_else(|| result.get("turnId"))
        .or_else(|| result.get("turn_id"))
        .or_else(|| result.get("id"))
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn parse_model_list_result(result: &Json) -> Vec<String> {
    let items = result
        .get("data")
        .or_else(|| result.get("models"))
        .or_else(|| result.get("items"))
        .and_then(Json::as_array)
        .or_else(|| result.as_array());
    let Some(items) = items else {
        return Vec::new();
    };
    let mut models = Vec::new();
    for item in items {
        let hidden = item.get("hidden").and_then(Json::as_bool).unwrap_or(false);
        if hidden {
            continue;
        }
        let id = item
            .as_str()
            .or_else(|| item.get("model").and_then(Json::as_str))
            .or_else(|| item.get("id").and_then(Json::as_str))
            .or_else(|| item.get("slug").and_then(Json::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(id) = id {
            if !models.iter().any(|existing| existing == id) {
                models.push(id.to_string());
            }
        }
    }
    models
}
