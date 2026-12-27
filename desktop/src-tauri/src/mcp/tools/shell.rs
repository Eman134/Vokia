use std::fmt::Write as _;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::claude::{PermissionRequest, PermissionVerdict};
use crate::i18n::{self, locale_from_app, Locale};
use crate::permissions::{ExecutionMode, PermissionGate};
use crate::shell_runner::{self, CommandOutcome, Ending, RunError, DEFAULT_TIMEOUT, MAX_TIMEOUT};
use crate::state::AppState;

use super::super::registry::{random_hex, Binding, ShellAccess};
use super::{parse, result, SHELL};

pub(super) const MAX_COMMANDS: usize = 16;
pub(super) const COMMAND_MAX_CHARS: usize = 4_000;
const AGGREGATE_OUTPUT_MAX_CHARS: usize = 24_000;
const AGGREGATE_OUTPUT_ECONOMIC_MAX_CHARS: usize = 12_000;
// O pedido entra no PermissionGate como o Bash nativo: regras salvas, modos e histórico de aprovação continuam valendo.
const GATE_TOOL: &str = "Bash";
const GATE_COMMAND_FIELD: &str = "command";
const REQUEST_ID_BYTES: usize = 16;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShellArgs {
    commands: Vec<String>,
    #[serde(default)]
    timeout_ms: Option<u64>,
}

struct AbortOnDrop(tauri::async_runtime::JoinHandle<Item>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

enum Item {
    Ran(CommandOutcome),
    Denied(Option<String>),
    Failed(String),
}

impl Item {
    fn succeeded(&self) -> bool {
        matches!(self, Item::Ran(CommandOutcome { ending: Ending::Exited(status), .. }) if status.success())
    }
}

pub(in crate::mcp) async fn call(app: &AppHandle, binding: &Binding, arguments: &Value) -> Value {
    let locale = locale_from_app(app);
    let Some(shell) = binding.shell.clone() else {
        return result(i18n::text(locale, "mcpShell.unavailable"), true);
    };
    let args = match parse::<ShellArgs>(locale, SHELL, arguments)
        .and_then(|args| validate(args, locale))
    {
        Ok(args) => args,
        Err(error) => return result(&error, true),
    };
    let limit = args
        .timeout_ms
        .map(|ms| Duration::from_millis(ms.max(1)))
        .unwrap_or(DEFAULT_TIMEOUT)
        .min(MAX_TIMEOUT);
    // Autoriza sequencialmente antes do pool paralelo para não empilhar vários cartões de permissão simultâneos.
    let mut verdicts = Vec::with_capacity(args.commands.len());
    for command in &args.commands {
        verdicts.push(authorize(app, binding, &shell, command).await);
    }
    let tasks: Vec<_> = args
        .commands
        .iter()
        .zip(verdicts)
        .map(|(command, verdict)| {
            let (app, binding, shell, command) =
                (app.clone(), binding.clone(), shell.clone(), command.clone());
            AbortOnDrop(tauri::async_runtime::spawn(async move {
                execute(&app, &binding, &shell, &command, limit, verdict).await
            }))
        })
        .collect();
    let mut items = Vec::with_capacity(tasks.len());
    for mut task in tasks {
        items.push(
            (&mut task.0)
                .await
                .unwrap_or_else(|error| Item::Failed(error.to_string())),
        );
    }
    let failed = items.iter().any(|item| !item.succeeded());
    let economic = matches!(
        app.state::<AppState>().economy.level(),
        crate::orchestrator::economy::EconomyLevel::Economic
    );
    let max_chars = if economic {
        AGGREGATE_OUTPUT_ECONOMIC_MAX_CHARS
    } else {
        AGGREGATE_OUTPUT_MAX_CHARS
    };
    let text = args
        .commands
        .iter()
        .zip(&items)
        .map(|(command, item)| render(command, item, limit, locale))
        .collect::<Vec<_>>()
        .join("\n");
    let text = cap_aggregate_output(&text, max_chars, locale);
    result(&text, failed)
}

fn validate(args: ShellArgs, locale: Locale) -> Result<ShellArgs, String> {
    if args.commands.is_empty() || args.commands.len() > MAX_COMMANDS {
        let max = MAX_COMMANDS.to_string();
        return Err(i18n::format(
            locale,
            "mcpShell.commandCountRange",
            &[("max", &max)],
        ));
    }
    if args
        .commands
        .iter()
        .any(|command| command.trim().is_empty())
    {
        return Err(i18n::text(locale, "mcpShell.emptyCommand").to_string());
    }
    if args
        .commands
        .iter()
        .any(|command| command.chars().count() > COMMAND_MAX_CHARS)
    {
        let max = COMMAND_MAX_CHARS.to_string();
        return Err(i18n::format(
            locale,
            "mcpShell.commandTooLong",
            &[("max", &max)],
        ));
    }
    Ok(args)
}

async fn execute(
    app: &AppHandle,
    binding: &Binding,
    shell: &ShellAccess,
    command: &str,
    limit: Duration,
    verdict: PermissionVerdict,
) -> Item {
    if let PermissionVerdict::Deny(reason) = verdict {
        return Item::Denied(reason);
    }
    let extra_env = shell_env_for_project(app, binding.project_id);
    match shell_runner::run_with_env(&shell.dir, command, limit, &extra_env).await {
        Ok(outcome) => Item::Ran(outcome),
        Err(error) => Item::Failed(describe_run_error(&error, locale_from_app(app))),
    }
}

fn shell_env_for_project(app: &AppHandle, project_id: i64) -> Vec<(String, String)> {
    let mut envs = Vec::new();
    if let Ok(app_dir) = app.path().app_data_dir() {
        let temp_dir = app_dir.join("temp");
        let _ = std::fs::create_dir_all(&temp_dir);
        envs.push((
            "VOKIA_TEMP_DIR".to_string(),
            temp_dir.to_string_lossy().into_owned(),
        ));
    }
    let db_state = app.state::<crate::db::DbState>();
    if let Ok(db) = db_state.require() {
        if let Ok(project) = db.project(project_id) {
            if let Some(cargo_env) = crate::projects::worktree::cargo_target_env(
                std::path::Path::new(&project.path),
                project.worktree_cache_rust,
            ) {
                envs.push(cargo_env);
            }
        }
    }
    envs
}

async fn authorize(
    app: &AppHandle,
    binding: &Binding,
    shell: &ShellAccess,
    command: &str,
) -> PermissionVerdict {
    let state = app.state::<AppState>();
    let planning = state.permissions.mode(app, &binding.origin()) == ExecutionMode::Planning;
    if !planning && crate::commands::command_allowlist::load_command_allowlist(app).allows(command) {
        return PermissionVerdict::Allow;
    }
    let Ok(id) = random_hex(REQUEST_ID_BYTES) else {
        return PermissionVerdict::Deny(None);
    };
    let item_id = binding.slot.lock().item_id.clone();
    let gate = PermissionGate {
        app,
        broker: &state.permissions,
        agent: binding.agent.clone(),
        project_id: binding.project_id,
        item_id,
        room_id: binding.room_id.clone(),
        granted: &shell.granted,
        grant_per_session: shell.grant_per_session,
    };
    gate.decide(PermissionRequest {
        id,
        tool: GATE_TOOL.to_string(),
        input: json!({ GATE_COMMAND_FIELD: command }),
    })
    .await
}

fn describe_run_error(error: &RunError, locale: Locale) -> String {
    match error {
        RunError::Capture(error) => {
            let err = error.to_string();
            i18n::format(locale, "mcpShell.captureFailed", &[("error", &err)])
        }
        RunError::Spawn(error) => {
            let err = error.to_string();
            i18n::format(locale, "mcpShell.spawnFailed", &[("error", &err)])
        }
        RunError::Wait(error) => {
            let err = error.to_string();
            i18n::format(locale, "mcpShell.waitFailed", &[("error", &err)])
        }
        RunError::ShellMissing => i18n::text(locale, "mcpShell.shellMissing").to_string(),
    }
}

fn render(command: &str, item: &Item, limit: Duration, locale: Locale) -> String {
    let mut out = format!("$ {command}\n");
    match item {
        Item::Denied(reason) => {
            out.push_str(i18n::text(locale, "mcpShell.deniedByUser"));
            if let Some(reason) = reason {
                let _ = write!(out, " {reason}");
            }
            out.push('\n');
        }
        Item::Failed(error) => {
            let _ = writeln!(out, "[{error}]");
        }
        Item::Ran(outcome) => {
            let elapsed = outcome.elapsed.as_millis();
            match &outcome.ending {
                Ending::Exited(status) => match status.code() {
                    Some(code) => {
                        let _ = writeln!(out, "[exit {code} · {elapsed} ms]");
                    }
                    None => {
                        let _ = writeln!(
                            out,
                            "[{} · {elapsed} ms]",
                            i18n::text(locale, "mcpShell.killedBySignal")
                        );
                    }
                },
                Ending::TimedOut => {
                    let seconds = limit.as_secs().to_string();
                    let _ = writeln!(
                        out,
                        "[{}]",
                        i18n::format(locale, "mcpShell.timedOut", &[("seconds", &seconds)])
                    );
                }
            }
            push_stream(&mut out, None, &outcome.stdout, locale);
            push_stream(&mut out, Some("stderr"), &outcome.stderr, locale);
        }
    }
    out
}

fn push_stream(
    out: &mut String,
    label: Option<&str>,
    captured: &shell_runner::Captured,
    locale: Locale,
) {
    let cleaned = super::shell_distill::distill(&strip_ansi(&captured.text));
    if cleaned.trim().is_empty() {
        return;
    }
    if let Some(label) = label {
        let _ = writeln!(out, "[{label}]");
    }
    out.push_str(cleaned.trim_end());
    out.push('\n');
    if captured.omitted_bytes > 0 {
        let bytes = captured.omitted_bytes.to_string();
        let _ = writeln!(
            out,
            "[{}]",
            i18n::format(locale, "mcpShell.truncated", &[("bytes", &bytes)])
        );
    }
}

fn strip_ansi(input: &str) -> String {
    if !input.as_bytes().contains(&0x1b) {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                // OSC (ex.: hyperlinks `\x1b]8;;url\x07` ou terminados por ST `\x1b\\`).
                // Se a sequência vier truncada sem terminador, para na quebra de linha para não engolir o resto.
                Some(']') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\n' || c == '\r' {
                            out.push(c);
                            break;
                        }
                        if c == '\x1b' && matches!(chars.peek(), Some('\\')) {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        out.push(ch);
    }
    out
}

fn cap_aggregate_output(text: &str, max_chars: usize, locale: Locale) -> String {
    let total_chars = text.chars().count();
    if total_chars <= max_chars {
        return text.to_string();
    }
    // Mantém início curto e prioriza o final onde ficam erros e resumos de execução.
    let head_budget = max_chars / 3;
    let tail_budget = max_chars.saturating_sub(head_budget);
    let head: String = text.chars().take(head_budget).collect();
    let tail: String = text
        .chars()
        .skip(total_chars.saturating_sub(tail_budget))
        .collect();
    let omitted_bytes = text.len().saturating_sub(head.len() + tail.len()).to_string();
    let notice = i18n::format(locale, "mcpShell.truncated", &[("bytes", &omitted_bytes)]);
    format!("{head}\n[{notice}]\n{tail}")
}
