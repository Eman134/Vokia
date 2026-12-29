use serde_json::{json, Map, Value};

use crate::action::Action;
use crate::flags::{
    all_values, get_one, missing_flag, next_val, parse_bool, parse_flags, parse_integer, require_one, unknown_arg_in,
    JsonInput,
};
use crate::text::{t, tf};

// Flag da CLI e campo do brief na ferramenta delegate; a validação dos obrigatórios fica no app.
const DELEGATE_BRIEF_FLAGS: [(&str, &str); 7] = [
    ("--what", "what"),
    ("--why", "why"),
    ("--where", "where"),
    ("--when", "when"),
    ("--done", "done"),
    ("--limits", "limits"),
    ("--returns", "returns"),
];
const DELEGATE_OPTIONAL_FLAGS: [(&str, &str); 3] = [("--kind", "kind"), ("--event", "event"), ("--item-id", "item_id")];

fn insert_optional(map: &mut Map<String, Value>, flags: &[(String, String)], pairs: &[(&str, &str)]) {
    for (flag, field) in pairs {
        if let Some(value) = get_one(flags, flag) {
            map.insert(field.to_string(), json!(value));
        }
    }
}

pub(crate) fn parse_request_decision(rest: &[String]) -> Result<Action, String> {
    let flags = parse_flags(rest, &["--kind", "--title", "--detail", "--option", "--questions"])?;
    let mut map = Map::new();
    map.insert("kind".to_string(), json!(require_one(&flags, "--kind")?));
    map.insert("title".to_string(), json!(require_one(&flags, "--title")?));
    insert_optional(&mut map, &flags, &[("--detail", "detail")]);
    let options = all_values(&flags, "--option");
    if !options.is_empty() {
        map.insert("options".to_string(), json!(options));
    }
    if let Some(raw) = get_one(&flags, "--questions") {
        let questions: Value = serde_json::from_str(&raw)
            .map_err(|error| tf("cli.questionsInvalid", &[("error", &error.to_string())]))?;
        map.insert("questions".to_string(), questions);
    }
    Ok(Action::call_tool("request_decision", Value::Object(map)))
}

pub(crate) fn parse_delegate(rest: &[String]) -> Result<Action, String> {
    let mut allowed = vec!["--agent", "--task", "--ping-seconds", "--notify"];
    allowed.extend(DELEGATE_BRIEF_FLAGS.iter().chain(&DELEGATE_OPTIONAL_FLAGS).map(|(flag, _)| *flag));
    let flags = parse_flags(rest, &allowed)?;
    let mut map = Map::new();
    map.insert("agent".to_string(), json!(require_one(&flags, "--agent")?));
    map.insert("task".to_string(), json!(require_one(&flags, "--task")?));
    insert_optional(&mut map, &flags, &DELEGATE_BRIEF_FLAGS);
    if let Some(raw_notify) = get_one(&flags, "--notify") {
        let notify = parse_bool("--notify", &raw_notify)?;
        map.insert("notify".to_string(), json!(notify));
    }
    insert_optional(&mut map, &flags, &DELEGATE_OPTIONAL_FLAGS);
    if let Some(seconds) = get_one(&flags, "--ping-seconds") {
        let seconds: u64 = seconds.parse().map_err(|_| t("cli.pingSecondsInvalid"))?;
        map.insert("ping_seconds".to_string(), json!(seconds));
    }
    Ok(Action::call_tool("delegate", Value::Object(map)))
}

pub(crate) fn parse_update_card(rest: &[String]) -> Result<Action, String> {
    let flags = parse_flags(
        rest,
        &[
            "--id",
            "--title",
            "--description",
            "--effort",
            "--execution-style",
            "--completed-stage-ids",
        ],
    )?;
    let mut map = Map::new();
    map.insert("id".to_string(), json!(require_one(&flags, "--id")?));
    insert_optional(
        &mut map,
        &flags,
        &[
            ("--title", "title"),
            ("--description", "description"),
            ("--execution-style", "execution_style"),
        ],
    );
    if let Some(raw_effort) = get_one(&flags, "--effort") {
        let effort = parse_integer::<i64>("--effort", &raw_effort)?;
        map.insert("effort".to_string(), json!(effort));
    }
    let stage_ids: Vec<String> = all_values(&flags, "--completed-stage-ids")
        .into_iter()
        .flat_map(|raw| {
            raw.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect();
    if !stage_ids.is_empty() {
        map.insert("completed_stage_ids".to_string(), json!(stage_ids));
    }
    Ok(Action::call_tool("update_card", Value::Object(map)))
}

pub(crate) fn parse_set_variable(rest: &[String]) -> Result<Action, String> {
    let mut values = Vec::new();
    let (mut as_int, mut share) = (false, false);
    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            flag @ ("--name" | "--op" | "--value") => {
                i += 1;
                values.push((flag.to_string(), next_val(rest, i, flag)?));
            }
            "--int" => as_int = true,
            "--share" => share = true,
            other => return Err(unknown_arg_in("set-variable", other)),
        }
        i += 1;
    }
    let mut map = Map::new();
    map.insert("name".to_string(), json!(require_one(&values, "--name")?));
    map.insert("op".to_string(), json!(require_one(&values, "--op")?));
    let raw_value = require_one(&values, "--value")?;
    let value = if as_int { json!(parse_integer::<i64>("--int", &raw_value)?) } else { json!(raw_value) };
    map.insert("value".to_string(), value);
    if share {
        map.insert("share".to_string(), json!(true));
    }
    Ok(Action::call_tool("set_variable", Value::Object(map)))
}

pub(crate) fn parse_save_item_plan<F>(rest: &[String], read_stdin: F) -> Result<Action, String>
where
    F: FnOnce() -> Result<String, String>,
{
    let mut item_id = None;
    let mut json_input = JsonInput::default();
    let mut i = 0;
    while i < rest.len() {
        if !json_input.accept(rest, &mut i)? {
            match rest[i].as_str() {
                "--item-id" => {
                    i += 1;
                    item_id = Some(next_val(rest, i, "--item-id")?);
                }
                other => return Err(unknown_arg_in("save-item-plan", other)),
            }
        }
        i += 1;
    }
    let item_id = item_id.ok_or_else(|| missing_flag("--item-id"))?;
    json_input.ensure_single()?;
    let mut plan = json_input.read_object(read_stdin)?.ok_or_else(|| t("cli.jsonOrStdinRequired"))?;
    plan.insert("item_id".to_string(), json!(item_id));
    Ok(Action::call_tool("save_item_plan", Value::Object(plan)))
}

pub(crate) fn parse_set_criterion(rest: &[String]) -> Result<Action, String> {
    let flags = parse_flags(
        rest,
        &["--artifact-id", "--criterion-id", "--done", "--blocked", "--blocked-reason"],
    )?;
    let artifact_id = require_one(&flags, "--artifact-id")?;
    let criterion_id = require_one(&flags, "--criterion-id")?;
    let mut map = Map::new();
    map.insert("artifact_id".to_string(), json!(artifact_id));
    map.insert("criterion_id".to_string(), json!(criterion_id));
    if let Some(raw_done) = get_one(&flags, "--done") {
        map.insert("done".to_string(), json!(parse_bool("--done", &raw_done)?));
    }
    if let Some(raw_blocked) = get_one(&flags, "--blocked") {
        map.insert("blocked".to_string(), json!(parse_bool("--blocked", &raw_blocked)?));
    }
    if let Some(reason) = get_one(&flags, "--blocked-reason") {
        map.insert("blocked_reason".to_string(), json!(reason));
    }
    if !map.contains_key("done") && !map.contains_key("blocked") {
        return Err(missing_flag("--done"));
    }
    Ok(Action::call_tool("artifact_set_criterion", Value::Object(map)))
}

pub(crate) fn parse_memory_graph_query(rest: &[String]) -> Result<Action, String> {
    let flags = parse_flags(rest, &["--query", "--limit", "--intent"])?;
    let mut map = Map::new();
    map.insert("query".to_string(), json!(require_one(&flags, "--query")?));
    insert_optional(&mut map, &flags, &[("--intent", "intent")]);
    if let Some(limit) = get_one(&flags, "--limit") {
        map.insert("limit".to_string(), json!(parse_integer::<usize>("--limit", &limit)?));
    }
    Ok(Action::call_tool("memory_graph_query", Value::Object(map)))
}

pub(crate) fn parse_memory_graph_save(rest: &[String]) -> Result<Action, String> {
    let flags = parse_flags(rest, &["--fact", "--category", "--card-id", "--file", "--keyword", "--relation"])?;
    let mut map = Map::new();
    map.insert("fact".to_string(), json!(require_one(&flags, "--fact")?));
    insert_optional(&mut map, &flags, &[("--category", "category"), ("--card-id", "card_id")]);
    for (flag, field) in [("--file", "files"), ("--keyword", "keywords")] {
        let values = all_values(&flags, flag);
        if !values.is_empty() {
            map.insert(field.to_string(), json!(values));
        }
    }
    let relations = all_values(&flags, "--relation")
        .iter()
        .map(|raw| parse_relation_flag(raw))
        .collect::<Result<Vec<Value>, String>>()?;
    if !relations.is_empty() {
        map.insert("relations".to_string(), Value::Array(relations));
    }
    Ok(Action::call_tool("memory_graph_save", Value::Object(map)))
}

// `predicado=destino`: o destino carrega `:` (memory:<id>, file:<p>), então o separador precisa ser outro.
fn parse_relation_flag(raw: &str) -> Result<Value, String> {
    match raw.split_once('=') {
        Some((predicate, to)) if !predicate.trim().is_empty() && !to.trim().is_empty() => {
            Ok(json!({ "predicate": predicate.trim(), "to": to.trim() }))
        }
        _ => Err(t("cli.relationFormat")),
    }
}
