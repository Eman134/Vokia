use serde_json::{json, Map, Value};

use crate::action::Action;
use crate::artifact::parse_artifact;
use crate::flag_commands::find_flag_command;
use crate::flags::{next_val, unknown_arg_in, JsonInput};
use crate::text::{t, tf};
use crate::tool_args::{
    parse_delegate, parse_memory_graph_query, parse_memory_graph_save, parse_request_decision,
    parse_save_item_plan, parse_set_criterion, parse_set_variable, parse_update_card,
};

const NO_ARG_COMMANDS: [(&str, &str); 4] = [
    ("get-variables", "get_variables"),
    ("get-orchestration", "get_orchestration"),
    ("list-agents", "list_agents"),
    ("list-movements", "list_movements"),
];

pub(crate) fn parse_args<F>(args: &[String], read_stdin: F) -> Result<Action, String>
where
    F: FnOnce() -> Result<String, String>,
{
    let Some((cmd, rest)) = args.split_first() else {
        return Ok(Action::Help);
    };
    let cmd = cmd.as_str();
    if let Some(command) = find_flag_command(cmd) {
        return command.parse(rest);
    }
    if let Some((_, tool)) = NO_ARG_COMMANDS.iter().find(|(cli, _)| *cli == cmd) {
        return no_args_cmd(tool, rest);
    }
    match cmd {
        "-h" | "--help" | "help" => Ok(Action::Help),
        "tools" => parse_tools(rest),
        "commands" => parse_commands(rest),
        "call" => parse_call(rest, read_stdin),
        "cmd" => parse_cmd(rest, read_stdin),
        "request-decision" => parse_request_decision(rest),
        "delegate" => parse_delegate(rest),
        "update-card" => parse_update_card(rest),
        "set-variable" => parse_set_variable(rest),
        "save-item-plan" => parse_save_item_plan(rest, read_stdin),
        "set-criterion" => parse_set_criterion(rest),
        "artifact" => parse_artifact(rest, read_stdin),
        "memory-graph-query" => parse_memory_graph_query(rest),
        "memory-graph-save" => parse_memory_graph_save(rest),
        other => Err(tf("cli.unknownSubcommand", &[("command", other)])),
    }
}

fn unknown_flag_in(command: &str, flag: &str) -> String {
    tf("cli.unknownFlagIn", &[("command", command), ("flag", flag)])
}

fn parse_tools(rest: &[String]) -> Result<Action, String> {
    let mut json_raw = false;
    for arg in rest {
        match arg.as_str() {
            "--json" => json_raw = true,
            other => return Err(unknown_flag_in("tools", other)),
        }
    }
    Ok(Action::ListTools { json_raw })
}

fn parse_commands(rest: &[String]) -> Result<Action, String> {
    let mut json_raw = false;
    let mut domain = None;
    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "--json" => json_raw = true,
            "--domain" => {
                i += 1;
                domain = Some(next_val(rest, i, "--domain")?);
            }
            other => return Err(unknown_flag_in("commands", other)),
        }
        i += 1;
    }
    Ok(Action::ListCommands { json_raw, domain })
}

fn no_args_cmd(tool: &str, rest: &[String]) -> Result<Action, String> {
    if !rest.is_empty() {
        return Err(tf("cli.noExtraArgs", &[("tool", tool)]));
    }
    Ok(Action::call_tool(tool, json!({})))
}

fn parse_call<F>(rest: &[String], read_stdin: F) -> Result<Action, String>
where
    F: FnOnce() -> Result<String, String>,
{
    let Some((tool, tail)) = rest.split_first() else {
        return Err(t("cli.callUsage"));
    };
    let mut json_input = JsonInput::default();
    let mut i = 0;
    while i < tail.len() {
        if !json_input.accept(tail, &mut i)? {
            return Err(unknown_arg_in("call", &tail[i]));
        }
        i += 1;
    }
    let arguments = json_input.read_object(read_stdin)?.unwrap_or_default();
    Ok(Action::call_tool(tool, Value::Object(arguments)))
}

// Flags livres viram campos em camelCase; `--json`/`--stdin` substituem todas elas.
fn parse_cmd<F>(rest: &[String], read_stdin: F) -> Result<Action, String>
where
    F: FnOnce() -> Result<String, String>,
{
    let Some((name, tail)) = rest.split_first() else {
        return Err(t("cli.cmdUsage"));
    };
    let mut json_input = JsonInput::default();
    let mut flags = Map::new();
    let mut i = 0;
    while i < tail.len() {
        if !json_input.accept(tail, &mut i)? {
            let arg = tail[i].as_str();
            let key = arg
                .strip_prefix("--")
                .filter(|key| !key.is_empty())
                .ok_or_else(|| unknown_arg_in("cmd", arg))?;
            i += 1;
            flags.insert(kebab_to_camel(key), parse_scalar_flag_value(&next_val(tail, i, arg)?));
        }
        i += 1;
    }
    json_input.ensure_single()?;
    if json_input.is_present() && !flags.is_empty() {
        return Err(t("cli.mixedJsonAndFlags"));
    }
    let arguments = json_input.read_object(read_stdin)?.unwrap_or(flags);
    Ok(Action::CallCommand { name: name.clone(), arguments: Value::Object(arguments) })
}

fn kebab_to_camel(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    let mut upper_next = false;
    for ch in key.chars() {
        if ch == '-' {
            upper_next = true;
        } else if upper_next {
            out.extend(ch.to_uppercase());
            upper_next = false;
        } else {
            out.push(ch);
        }
    }
    out
}

fn parse_scalar_flag_value(raw: &str) -> Value {
    match raw {
        "true" => json!(true),
        "false" => json!(false),
        _ => raw.parse::<i64>().map_or_else(|_| json!(raw), |num| json!(num)),
    }
}
