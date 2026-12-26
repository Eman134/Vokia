use serde_json::{json, Map, Value};

use crate::action::Action;
use crate::flags::{missing_flag, next_val, parse_bool, parse_integer, parse_json_object, unknown_arg_in};
use crate::text::{t, tf};

const ARTIFACT_OPS: [&str; 5] = ["list", "read", "create", "update", "check"];
const ARTIFACT_TEXT_FLAGS: [&str; 6] = ["--id", "--kind", "--title", "--summary", "--body", "--file-path"];
const ARTIFACT_EDIT_FIELDS: [&str; 5] = ["title", "summary", "body", "tags", "file_path"];

// O corpo Markdown longo entra por --stdin; as demais flags e --json montam o resto dos argumentos da tool.
pub(crate) fn parse_artifact<F>(rest: &[String], read_stdin: F) -> Result<Action, String>
where
    F: FnOnce() -> Result<String, String>,
{
    let mut op = None;
    let mut raw_json = None;
    let mut from_stdin = false;
    let mut flags = Map::new();
    let mut i = 0;
    while i < rest.len() {
        let flag = rest[i].as_str();
        match flag {
            "--op" => {
                i += 1;
                op = Some(next_val(rest, i, flag)?);
            }
            "--json" => {
                i += 1;
                raw_json = Some(next_val(rest, i, flag)?);
            }
            "--stdin" => from_stdin = true,
            _ if is_value_flag(flag) => {
                i += 1;
                let (field, value) = artifact_flag(flag, &next_val(rest, i, flag)?)?;
                flags.insert(field, value);
            }
            other => return Err(unknown_arg_in("artifact", other)),
        }
        i += 1;
    }
    let op = validate_op(op)?;
    if raw_json.is_some() && from_stdin {
        return Err(t("cli.jsonOrStdin"));
    }
    if from_stdin && flags.contains_key("body") {
        return Err(t("cli.bodyOrStdin"));
    }
    let mut arguments = raw_json.as_deref().map(parse_json_object).transpose()?.unwrap_or_default();
    if from_stdin {
        // CRLF do terminal do Windows não pode entrar no corpo Markdown.
        arguments.insert("body".to_string(), json!(read_stdin()?.replace("\r\n", "\n")));
    }
    arguments.extend(flags);
    arguments.insert("op".to_string(), json!(op));
    require_artifact_fields(&op, &arguments)?;
    Ok(Action::call_tool("artifact", Value::Object(arguments)))
}

fn is_value_flag(flag: &str) -> bool {
    ARTIFACT_TEXT_FLAGS.contains(&flag) || matches!(flag, "--tags" | "--index" | "--done" | "--expected-updated-at")
}

fn artifact_flag(flag: &str, raw: &str) -> Result<(String, Value), String> {
    let value = match flag {
        "--tags" => {
            let tags: Vec<&str> = raw.split(',').map(str::trim).filter(|tag| !tag.is_empty()).collect();
            json!(tags)
        }
        "--index" => json!(parse_integer::<u64>(flag, raw)?),
        "--done" => json!(parse_bool(flag, raw)?),
        "--expected-updated-at" => json!(parse_integer::<i64>(flag, raw)?),
        _ => json!(raw),
    };
    Ok((flag[2..].replace('-', "_"), value))
}

fn validate_op(op: Option<String>) -> Result<String, String> {
    let op = op.ok_or_else(|| missing_flag("--op"))?;
    if !ARTIFACT_OPS.contains(&op.as_str()) {
        return Err(tf("cli.artifactOpInvalid", &[("ops", &ARTIFACT_OPS.join(", ")), ("op", &op)]));
    }
    Ok(op)
}

fn require_artifact_fields(op: &str, arguments: &Map<String, Value>) -> Result<(), String> {
    let required: &[&str] = match op {
        "read" | "update" => &["id"],
        "create" => &["kind", "title"],
        "check" => &["id", "index", "done"],
        _ => &[],
    };
    if let Some(missing) = required.iter().find(|field| !arguments.contains_key(**field)) {
        return Err(missing_flag(&format!("--{}", missing.replace('_', "-"))));
    }
    let has_edit = ARTIFACT_EDIT_FIELDS.iter().any(|field| arguments.contains_key(*field));
    if op == "update" && !has_edit {
        return Err(t("cli.artifactEditRequired"));
    }
    Ok(())
}
