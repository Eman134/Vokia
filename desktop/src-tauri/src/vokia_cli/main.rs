mod action;
mod args;
mod artifact;
mod flag_commands;
mod flags;
mod http;
mod output;
mod text;
mod tool_args;
#[allow(dead_code)]
#[path = "../tool_limits.rs"]
mod tool_limits;

use std::env;
use std::process::ExitCode;

use serde_json::Value;

use action::Action;
use args::parse_args;
use flags::read_stdin_utf8;
use http::{parse_loopback_url, post_json, Endpoint};
use output::{extract_content_text, print_help, print_named_list};
use text::{init_locale, t, tf};

const ENV_URL: &str = "VOKIA_URL";
const ENV_TOKEN: &str = "VOKIA_TOKEN";
const USAGE_EXIT: u8 = 2;
const RUNTIME_EXIT: u8 = 1;
const HTTP_OK: u16 = 200;

struct Failure {
    code: u8,
    message: String,
}

impl Failure {
    fn usage(message: String) -> Self {
        Self { code: USAGE_EXIT, message }
    }

    fn runtime(message: String) -> Self {
        Self { code: RUNTIME_EXIT, message }
    }

    fn report(self) -> ExitCode {
        eprintln!("{}", self.message);
        ExitCode::from(self.code)
    }
}

fn main() -> ExitCode {
    init_locale();
    let args: Vec<String> = env::args().skip(1).collect();
    let action = match parse_args(&args, read_stdin_utf8) {
        Ok(action) => action,
        Err(message) => return Failure::usage(tf("cli.errorPrefix", &[("message", &message)])).report(),
    };
    let Some(request) = action.rpc_request() else {
        print_help();
        return ExitCode::SUCCESS;
    };
    match call_server(&request) {
        Ok(result) => render(&action, &result),
        Err(failure) => failure.report(),
    }
}

fn call_server(request: &Value) -> Result<Value, Failure> {
    let url = required_env(ENV_URL)?;
    let token = required_env(ENV_TOKEN)?;
    let endpoint: Endpoint = parse_loopback_url(&url)
        .map_err(|error| Failure::usage(tf("cli.invalidUrl", &[("name", ENV_URL), ("error", &error)])))?;
    let (status, body) = post_json(&endpoint, &token, &request.to_string())
        .map_err(|error| Failure::runtime(tf("cli.connectionFailed", &[("error", &error)])))?;
    rpc_result(status, &body)
}

fn required_env(name: &str) -> Result<String, Failure> {
    env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| Failure::usage(tf("cli.envMissing", &[("name", name)])))
}

fn rpc_result(status: u16, body: &str) -> Result<Value, Failure> {
    if status != HTTP_OK {
        let status = status.to_string();
        let detail = body.trim();
        return Err(Failure::runtime(if detail.is_empty() {
            tf("cli.httpStatus", &[("status", &status)])
        } else {
            tf("cli.httpStatusDetail", &[("status", &status), ("detail", detail)])
        }));
    }
    let mut rpc: Value = serde_json::from_str(body)
        .map_err(|error| Failure::runtime(tf("cli.invalidJsonResponse", &[("error", &error.to_string())])))?;
    if let Some(error) = rpc.get("error").filter(|value| !value.is_null()) {
        let message = error.get("message").and_then(Value::as_str).map(str::to_string);
        return Err(Failure::runtime(message.unwrap_or_else(|| error.to_string())));
    }
    rpc.get_mut("result").map(Value::take).ok_or_else(|| Failure::runtime(t("cli.missingResult")))
}

fn render(action: &Action, result: &Value) -> ExitCode {
    match action {
        Action::ListTools { json_raw } | Action::ListCommands { json_raw, .. } => {
            if *json_raw {
                println!("{}", serde_json::to_string_pretty(result).unwrap_or_else(|_| result.to_string()));
            } else {
                let key = if matches!(action, Action::ListTools { .. }) { "tools" } else { "commands" };
                print_named_list(result, key);
            }
            ExitCode::SUCCESS
        }
        Action::CallTool { .. } | Action::CallCommand { .. } | Action::Help => {
            let text = extract_content_text(result);
            if result.get("isError").and_then(Value::as_bool) == Some(true) {
                return Failure::runtime(if text.is_empty() { t("cli.toolFailed") } else { text }).report();
            }
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
use http::parse_http_response;

#[cfg(test)]
#[path = "../../tests/unit/vokia_cli_tests.rs"]
mod tests;
