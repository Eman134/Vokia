use serde_json::Value;

use crate::i18n::Locale;

use super::catalog;
use super::scope::Scope;

const VALID_TYPES: &[&str] = &[
    "string", "integer", "number", "boolean", "array", "object", "null",
];

fn validate_schema_node(cmd: &str, path: &str, node: &Value, problems: &mut Vec<String>) {
    let Some(obj) = node.as_object() else {
        problems.push(format!("{cmd} ({path}): nó de schema não é objeto"));
        return;
    };

    if let Some(kind) = obj.get("type") {
        match kind {
            Value::String(s) => {
                if !VALID_TYPES.contains(&s.as_str()) {
                    problems.push(format!("{cmd} ({path}): tipo inválido `{s}`"));
                }
            }
            Value::Array(arr) => {
                if arr.is_empty() {
                    problems.push(format!("{cmd} ({path}): array `type` vazio"));
                }
                for item in arr {
                    match item.as_str() {
                        Some(s) if VALID_TYPES.contains(&s) => {}
                        Some(s) => problems.push(format!("{cmd} ({path}): tipo inválido `{s}`")),
                        None => problems.push(format!("{cmd} ({path}): item de `type` não é string")),
                    }
                }
            }
            _ => problems.push(format!("{cmd} ({path}): `type` deve ser string ou array")),
        }
    } else if !obj.contains_key("anyOf") && !obj.contains_key("oneOf") {
        problems.push(format!("{cmd} ({path}): falta `type` (ou `anyOf`/`oneOf`)"));
    }

    if let Some(enum_val) = obj.get("enum") {
        match enum_val.as_array() {
            Some(arr) if !arr.is_empty() => {}
            _ => problems.push(format!("{cmd} ({path}): `enum` deve ser array não vazio")),
        }
    }

    if let Some(props) = obj.get("properties") {
        let Some(props_obj) = props.as_object() else {
            problems.push(format!("{cmd} ({path}): `properties` deve ser objeto"));
            return;
        };

        if let Some(req) = obj.get("required") {
            let Some(req_arr) = req.as_array() else {
                problems.push(format!("{cmd} ({path}): `required` deve ser array"));
                return;
            };
            for field in req_arr {
                let Some(name) = field.as_str() else {
                    problems.push(format!("{cmd} ({path}): item de `required` não é string"));
                    continue;
                };
                if !props_obj.contains_key(name) {
                    problems.push(format!(
                        "{cmd} ({path}): campo required `{name}` não existe em `properties`"
                    ));
                }
            }
        }

        for (key, prop) in props_obj {
            validate_schema_node(cmd, &format!("{path}.{key}"), prop, problems);
        }
    } else if let Some(req) = obj.get("required") {
        if req.as_array().is_some_and(|arr| !arr.is_empty()) {
            problems.push(format!(
                "{cmd} ({path}): `required` definido sem `properties`"
            ));
        }
    }

    if let Some(items) = obj.get("items") {
        validate_schema_node(cmd, &format!("{path}[]"), items, problems);
    }
}

#[test]
fn todos_os_schemas_do_dispatcher_sao_validos_e_consistentes() {
    let mut problems = Vec::new();
    for locale in [Locale::PtBr, Locale::EnUs] {
        for command in catalog() {
            let schema = (command.schema)(locale);
            validate_schema_node(command.name, "$", &schema, &mut problems);
        }
    }
    assert!(
        problems.is_empty(),
        "schemas inválidos no dispatcher:\n{}",
        problems.join("\n")
    );
}

const ROUTES: &[&str] = &[
    include_str!("../src/commands/dispatcher/routes/agents.rs"),
    include_str!("../src/commands/dispatcher/routes/analytics.rs"),
    include_str!("../src/commands/dispatcher/routes/artifacts.rs"),
    include_str!("../src/commands/dispatcher/routes/attachments.rs"),
    include_str!("../src/commands/dispatcher/routes/backlog.rs"),
    include_str!("../src/commands/dispatcher/routes/channels.rs"),
    include_str!("../src/commands/dispatcher/routes/inbox.rs"),
    include_str!("../src/commands/dispatcher/routes/learning.rs"),
    include_str!("../src/commands/dispatcher/routes/orchestration.rs"),
    include_str!("../src/commands/dispatcher/routes/permissions.rs"),
    include_str!("../src/commands/dispatcher/routes/projects.rs"),
    include_str!("../src/commands/dispatcher/routes/providers.rs"),
    include_str!("../src/commands/dispatcher/routes/pty.rs"),
    include_str!("../src/commands/dispatcher/routes/roles.rs"),
    include_str!("../src/commands/dispatcher/routes/search.rs"),
    include_str!("../src/commands/dispatcher/routes/settings.rs"),
    include_str!("../src/commands/dispatcher/routes/tasks.rs"),
    include_str!("../src/commands/dispatcher/routes/team.rs"),
    include_str!("../src/commands/dispatcher/routes/transcription.rs"),
    include_str!("../src/commands/dispatcher/routes/usage.rs"),
    include_str!("../src/commands/dispatcher/routes/workspace.rs"),
];

// O braço do comando em `routes/`: do nome até o próximo braço.
fn route_arm(name: &str) -> Option<String> {
    let quoted = format!("\"{name}\"");
    ROUTES.iter().find_map(|source| {
        let start = source.find(&quoted)?;
        let body = &source[start + source[start..].find("=>")? + 2..];
        let end = body
            .match_indices("\n        ")
            .map(|(at, indent)| (at, &body[at + indent.len()..]))
            .find(|(_, rest)| rest.starts_with('"') || rest.starts_with("_ =>"))
            .map_or(body.len(), |(at, _)| at);
        Some(body[..end].to_string())
    })
}

#[test]
fn comando_com_argumentos_publica_um_schema_e_o_escopo_aparece_nele() {
    let mut problems = Vec::new();
    for command in catalog().iter().filter(|command| command.policy.is_agent_callable()) {
        let schema = (command.schema)(Locale::PtBr);
        let publishes = |field: &str| schema["properties"].get(field).is_some();
        let Some(arm) = route_arm(command.name) else {
            problems.push(format!("{}: sem rota", command.name));
            continue;
        };
        if arm.contains("parse_args") && schema["properties"].as_object().is_none_or(|fields| fields.is_empty()) {
            problems.push(format!("{}: recebe argumentos, mas publica um schema vazio", command.name));
        }
        match command.scope {
            Scope::Project if !publishes("projectId") => {
                problems.push(format!("{}: escopo de projeto sem projectId no schema", command.name));
            }
            Scope::OwnedById(owner) if !publishes(owner.id_field()) => {
                problems.push(format!(
                    "{}: escopo pelo dono sem {} no schema",
                    command.name,
                    owner.id_field()
                ));
            }
            Scope::Global if publishes("projectId") => {
                problems.push(format!("{}: recebe projectId, mas não impõe o projeto do agente", command.name));
            }
            _ => {}
        }
    }
    assert!(problems.is_empty(), "contratos divergentes:\n{}", problems.join("\n"));
}
