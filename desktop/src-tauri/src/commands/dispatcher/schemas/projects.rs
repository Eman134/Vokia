use serde_json::{json, Value};

use crate::i18n::Locale;

use super::common::obj_schema;

pub(in crate::commands::dispatcher) fn schema_create_project(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "input": {
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "symbol": { "type": "string", "description": "folder | rocket | code | shield | package | bug | wrench | sparkles | compass | key | box" },
                    "description": { "type": "string" },
                    "color": { "type": "string" },
                    "origin": {
                        "type": "object",
                        "properties": {
                            "kind": { "type": "string", "enum": ["folder", "github"] },
                            "path": { "type": "string" },
                            "repo": { "type": "string" },
                            "mode": { "type": "string", "enum": ["link", "clone"] }
                        },
                        "required": ["kind"]
                    }
                },
                "required": ["name", "symbol", "description", "origin"]
            }
        }),
        &["input"],
    )
}

pub(in crate::commands::dispatcher) fn schema_update_project(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "id": { "type": "integer", "description": "ID do projeto a atualizar." },
            "input": {
                "type": "object",
                "description": "PATCH parcial: informe apenas os campos que deseja alterar. Campos omitidos mantêm o valor atual.",
                "properties": {
                    "name": { "type": "string" },
                    "symbol": { "type": "string", "description": "Ícone conhecido, ex.: folder | code | terminal | gitBranch | cpu | database | globe | rocket | layers | shield | package | bug | wrench | sparkles | compass | key | box" },
                    "description": { "type": "string" },
                    "color": { "type": ["string", "null"], "description": "rose | peach | yellow | green | teal | blue | purple | pink | indigo | cyan | emerald | lime | amber | orange | slate | crimson (ou null/vazio para limpar)." },
                    "setupCommand": { "type": ["string", "null"], "description": "Comando de preparo da worktree (string vazia limpa)." },
                    "teardownCommand": { "type": ["string", "null"], "description": "Comando de encerramento da worktree (string vazia limpa)." },
                    "worktreeCopyPaths": { "type": ["string", "null"] },
                    "worktreeCacheNode": { "type": "boolean" },
                    "worktreeCacheRust": { "type": "boolean" },
                    "verificationCommands": { "type": ["string", "null"] },
                    "verificationMaxAttempts": { "type": "integer", "minimum": 1, "maximum": 10 }
                }
            }
        }),
        &["id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_create_sprint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "name": { "type": "string" },
            "goal": { "type": "string" },
            "startsAt": { "type": ["integer", "null"] },
            "endsAt": { "type": ["integer", "null"] },
            "status": { "type": "string", "enum": ["planejada", "ativa", "encerrada"] },
        }),
        &["projectId", "name"],
    )
}

pub(in crate::commands::dispatcher) fn schema_update_sprint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "name": { "type": "string" },
            "goal": { "type": "string" },
            "startsAt": { "type": ["integer", "null"] },
            "endsAt": { "type": ["integer", "null"] },
            "status": { "type": "string", "enum": ["planejada", "ativa", "encerrada"] },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_close_sprint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
            "movePendingToSprintId": { "type": ["string", "null"] },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_delete_sprint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_item_sprint(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "sprintId": { "type": ["string", "null"] },
        }),
        &["projectId", "itemId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_link_git_ref(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "kind": { "type": "string", "enum": ["commit", "branch", "pr", "issue"] },
            "refId": { "type": "string" },
            "label": { "type": "string" },
            "url": { "type": "string" },
        }),
        &["projectId", "itemId", "kind", "refId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_unlink_git_ref(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "linkId": { "type": "string" },
        }),
        &["projectId", "itemId", "linkId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_list_github_items(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "kind": { "type": "string", "enum": ["issue", "pr"] },
            "search": { "type": "string" },
            "limit": { "type": "integer" },
        }),
        &["projectId", "kind"],
    )
}

pub(in crate::commands::dispatcher) fn schema_fetch_github_item(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "reference": { "type": "string" },
        }),
        &["projectId", "reference"],
    )
}

pub(in crate::commands::dispatcher) fn schema_list_tracker_issues(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "provider": { "type": "string", "enum": ["github", "linear"] },
            "search": { "type": "string" },
            "limit": { "type": "integer" },
        }),
        &["projectId", "provider"],
    )
}

pub(in crate::commands::dispatcher) fn schema_import_tracker_issues(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "issues": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "provider": { "type": "string", "enum": ["github", "linear"] },
                        "key": { "type": "string" },
                        "title": { "type": "string" },
                        "url": { "type": "string" },
                        "body": { "type": "string" },
                    },
                    "required": ["provider", "key", "title", "url"],
                },
            },
        }),
        &["projectId", "issues"],
    )
}

pub(in crate::commands::dispatcher) fn schema_set_project_card_settings(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "defaultWorkspaceMode": { "type": ["string", "null"], "enum": ["worktree", "local", null] },
            "defaultBaseRef": { "type": ["string", "null"] },
            "closeIssuesOnDone": { "type": "boolean" },
            "linearTeamKey": { "type": ["string", "null"] },
        }),
        &["projectId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_create_project_worktree(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "baseRef": { "type": "string" },
            "branch": { "type": "string" },
            "name": { "type": "string" },
            "useExistingBranch": { "type": "boolean" },
        }),
        &["projectId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_prepare_item_workspace(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "itemId": { "type": "string" },
            "workspace": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["auto", "worktree", "local"] },
                    "baseRef": { "type": "string" },
                    "branch": { "type": "string" },
                    "useExistingBranch": { "type": "boolean" },
                    "pullRequest": { "type": "integer" },
                    "copyFrom": {
                        "type": "object",
                        "properties": {
                            "itemId": { "type": "string" },
                            "includeChanges": { "type": "boolean" },
                        },
                    },
                },
            },
        }),
        &["projectId", "itemId", "workspace"],
    )
}

pub(in crate::commands::dispatcher) fn schema_list_git_refs(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "limit": { "type": "integer" },
        }),
        &["projectId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_list_project_files(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "query": { "type": "string" },
            "limit": { "type": "integer", "minimum": 1, "maximum": 200 },
        }),
        &["projectId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_id_required(_locale: Locale) -> Value {
    obj_schema(json!({ "id": { "type": "integer" } }), &["id"])
}

pub(in crate::commands::dispatcher) fn schema_pin_project(_locale: Locale) -> Value {
    obj_schema(json!({ "id": { "type": ["integer", "null"], "description": "ID do projeto a fixar, ou null para desafixar." } }), &[])
}

pub(in crate::commands::dispatcher) fn schema_set_thread_pinned(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "key": { "type": "string", "description": "Chave da thread: thread:<projectId>:<itemId> ou room:<roomId>." },
            "pinned": { "type": "boolean" },
        }),
        &["key", "pinned"],
    )
}

pub(in crate::commands::dispatcher) fn schema_inspect_folder(_locale: Locale) -> Value {
    obj_schema(json!({ "path": { "type": "string" } }), &["path"])
}

pub(in crate::commands::dispatcher) fn schema_inspect_github_repo(_locale: Locale) -> Value {
    obj_schema(json!({ "repo": { "type": "string", "description": "owner/repo ou URL do GitHub." } }), &["repo"])
}

pub(in crate::commands::dispatcher) fn schema_clear_conversation(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "scope": {
                "type": ["object", "null"],
                "properties": {
                    "kind": { "type": "string", "enum": ["all", "general", "channel", "thread", "triage"] },
                    "channelId": { "type": ["integer", "null"] },
                    "itemIds": { "type": "array", "items": { "type": "string" } },
                    "itemId": { "type": ["string", "null"] },
                },
            },
        }),
        &["projectId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_delete_permission_rule(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "tool": { "type": "string" },
            "command": { "type": "string" },
        }),
        &["projectId", "tool", "command"],
    )
}

pub(in crate::commands::dispatcher) fn schema_workspace_file_path(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "rootPath": { "type": ["string", "null"] },
            "relativePath": { "type": "string" },
        }),
        &["projectId", "relativePath"],
    )
}

pub(in crate::commands::dispatcher) fn schema_workspace_git_status(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "rootPath": { "type": ["string", "null"] },
            "baseRef": { "type": ["string", "null"] },
            "targetRef": { "type": ["string", "null"] },
            "includeTotals": { "type": "boolean" },
        }),
        &["projectId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_git_checkout_branch(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "rootPath": { "type": ["string", "null"] },
            "branch": { "type": "string" },
        }),
        &["projectId", "branch"],
    )
}

pub(in crate::commands::dispatcher) fn schema_load_history_page(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "scopeKind": { "type": ["string", "null"] },
            "channelId": { "type": ["integer", "null"] },
            "itemId": { "type": ["string", "null"] },
            "beforeId": { "type": ["integer", "null"] },
            "limit": { "type": ["integer", "null"] },
        }),
        &["projectId"],
    )
}

pub(in crate::commands::dispatcher) fn schema_discard_attachment(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "id": { "type": "string" },
        }),
        &["projectId", "id"],
    )
}

pub(in crate::commands::dispatcher) fn schema_list_workspace_dir(_locale: Locale) -> Value {
    obj_schema(
        json!({
            "projectId": { "type": "integer" },
            "rootPath": { "type": ["string", "null"] },
            "relativePath": { "type": ["string", "null"] },
            "showHidden": { "type": "boolean" },
        }),
        &["projectId"],
    )
}
