use serde_json::{json, Value as Json};

use crate::claude::{Access, PermissionRequest, PermissionVerdict};
use crate::permissions::{ExecutionMode, PermissionGate};

pub(super) async fn handle_permission_request(
    params: &Json,
    access: Access<'_>,
    gate: Option<&PermissionGate<'_>>,
) -> Json {
    let tool_call = params.get("toolCall").unwrap_or(params);
    let call_id = tool_call
        .get("toolCallId")
        .or_else(|| tool_call.get("id"))
        .and_then(Json::as_str)
        .unwrap_or("acp-perm")
        .to_string();
    // O título é texto livre; o kind diz ao gate a categoria real (leitura, edição ou execução).
    let canonical_tool = match tool_call.get("kind").and_then(Json::as_str) {
        Some("read") => Some("Read"),
        Some("search") => Some("Grep"),
        Some("fetch") => Some("WebFetch"),
        Some("edit" | "delete") => Some("Edit"),
        Some("execute") => Some("Bash"),
        _ => None,
    };
    let tool_name = canonical_tool
        .map(Json::from)
        .as_ref()
        .or_else(|| tool_call.get("title"))
        .or_else(|| tool_call.get("kind"))
        .or_else(|| tool_call.get("name"))
        .and_then(Json::as_str)
        .unwrap_or("Bash")
        .to_string();
    let input = tool_call
        .get("rawInput")
        .or_else(|| tool_call.get("input"))
        .cloned()
        .unwrap_or(Json::Null);

    let options = params
        .get("options")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();

    // O gate do projeto pode aprovar sozinho (modo automático); um turno isolado nunca ganha ferramenta.
    let verdict = if matches!(access, Access::Isolated) {
        PermissionVerdict::Deny(None)
    } else if let Some(g) = gate {
        g.clone()
            .decide(PermissionRequest {
                id: call_id,
                tool: tool_name,
                input,
            })
            .await
    } else {
        match access {
            Access::Project(p) if p.mode != ExecutionMode::Planning => PermissionVerdict::Allow,
            _ => PermissionVerdict::Deny(None),
        }
    };

    match verdict {
        PermissionVerdict::Allow => {
            let allow_id = pick_option_id(&options, &["allow_once", "allow_always", "allow"])
                .unwrap_or_else(|| "allow-once".to_string());
            json!({
                "outcome": {
                    "outcome": "selected",
                    "optionId": allow_id,
                }
            })
        }
        PermissionVerdict::Deny(_) => {
            if let Some(reject_id) =
                pick_option_id(&options, &["reject_once", "reject_always", "deny"])
            {
                json!({
                    "outcome": {
                        "outcome": "selected",
                        "optionId": reject_id,
                    }
                })
            } else {
                json!({
                    "outcome": {
                        "outcome": "cancelled"
                    }
                })
            }
        }
    }
}

pub(super) fn pick_option_id(options: &[Json], preferred_kinds: &[&str]) -> Option<String> {
    for kind in preferred_kinds {
        for opt in options {
            let opt_kind = opt.get("kind").and_then(Json::as_str).unwrap_or("");
            if opt_kind.eq_ignore_ascii_case(kind) {
                if let Some(id) = opt.get("optionId").and_then(Json::as_str) {
                    return Some(id.to_string());
                }
            }
        }
    }
    None
}
