use std::fmt::Write as _;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::claude::{PermissionRequest, PermissionVerdict};
use crate::i18n::{locale_from_app, tr, Locale};
use crate::permissions::shell_policy::allowlisted;
use crate::permissions::PermissionGate;
use crate::shell_runner::{self, CommandOutcome, Ending, RunError, DEFAULT_TIMEOUT, MAX_TIMEOUT};
use crate::state::AppState;

use super::super::registry::{random_hex, Binding, ShellAccess};
use super::{parse, result, SHELL};

pub(super) const MAX_COMMANDS: usize = 16;
pub(super) const COMMAND_MAX_CHARS: usize = 4_000;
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
        return result(
            tr(
                locale,
                "A tool shell só está disponível em projetos no nível Liberado.",
                "The shell tool is only available in projects at the Unrestricted level.",
            ),
            true,
        );
    };
    let args = match parse::<ShellArgs>(SHELL, arguments).and_then(|args| validate(args, locale)) {
        Ok(args) => args,
        Err(error) => return result(&error, true),
    };
    let limit = args
        .timeout_ms
        .map_or(DEFAULT_TIMEOUT, Duration::from_millis)
        .min(MAX_TIMEOUT);
    let tasks: Vec<_> = args
        .commands
        .iter()
        .map(|command| {
            let (app, binding, shell, command) = (app.clone(), binding.clone(), shell.clone(), command.clone());
            tauri::async_runtime::spawn(async move { execute(&app, &binding, &shell, &command, limit).await })
        })
        .collect();
    let mut items = Vec::with_capacity(tasks.len());
    for task in tasks {
        items.push(task.await.unwrap_or_else(|error| Item::Failed(error.to_string())));
    }
    let failed = items.iter().any(|item| !item.succeeded());
    let text = args
        .commands
        .iter()
        .zip(&items)
        .map(|(command, item)| render(command, item, limit, locale))
        .collect::<Vec<_>>()
        .join("\n");
    result(&text, failed)
}

fn validate(args: ShellArgs, locale: Locale) -> Result<ShellArgs, String> {
    if args.commands.is_empty() || args.commands.len() > MAX_COMMANDS {
        return Err(format!(
            "{} {MAX_COMMANDS}.",
            tr(locale, "Envie de 1 a", "Send from 1 to"),
        ));
    }
    if args.commands.iter().any(|command| command.trim().is_empty()) {
        return Err(tr(locale, "Comando vazio no lote.", "Empty command in the batch.").to_string());
    }
    if args.commands.iter().any(|command| command.chars().count() > COMMAND_MAX_CHARS) {
        return Err(format!(
            "{} {COMMAND_MAX_CHARS}.",
            tr(locale, "Comando passa do limite de caracteres:", "Command exceeds the character limit:"),
        ));
    }
    Ok(args)
}

async fn execute(app: &AppHandle, binding: &Binding, shell: &ShellAccess, command: &str, limit: Duration) -> Item {
    if let PermissionVerdict::Deny(reason) = authorize(app, binding, shell, command).await {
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
        envs.push(("VOKIA_TEMP_DIR".to_string(), temp_dir.to_string_lossy().into_owned()));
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

async fn authorize(app: &AppHandle, binding: &Binding, shell: &ShellAccess, command: &str) -> PermissionVerdict {
    if allowlisted(command) {
        return PermissionVerdict::Allow;
    }
    let Ok(id) = random_hex(REQUEST_ID_BYTES) else {
        return PermissionVerdict::Deny(None);
    };
    let state = app.state::<AppState>();
    let item_id = binding.slot.lock().item_id.clone();
    let gate = PermissionGate {
        app,
        broker: &state.permissions,
        agent: binding.agent.clone(),
        project_id: binding.project_id,
        item_id,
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
        RunError::Capture(error) => format!(
            "{} {error}",
            tr(locale, "Falha ao preparar a captura da saída:", "Failed to prepare output capture:")
        ),
        RunError::Spawn(error) => format!("{} {error}", tr(locale, "Falha ao iniciar:", "Failed to start:")),
        RunError::Wait(error) => format!(
            "{} {error}",
            tr(locale, "Falha ao aguardar o processo:", "Failed to wait for the process:")
        ),
        RunError::ShellMissing => tr(
            locale,
            "O comando precisa de shell e o Git Bash não foi encontrado.",
            "The command needs a shell and Git Bash was not found.",
        )
        .to_string(),
    }
}

fn render(command: &str, item: &Item, limit: Duration, locale: Locale) -> String {
    let mut out = format!("$ {command}\n");
    match item {
        Item::Denied(reason) => {
            out.push_str(tr(locale, "[negado pelo usuário]", "[denied by the user]"));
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
                        let _ = writeln!(out, "[{} · {elapsed} ms]", tr(locale, "encerrado por sinal", "killed by signal"));
                    }
                },
                Ending::TimedOut => {
                    let _ = writeln!(
                        out,
                        "[{} {} s]",
                        tr(locale, "tempo esgotado, processo encerrado após", "timed out, process killed after"),
                        limit.as_secs()
                    );
                }
            }
            push_stream(&mut out, None, &outcome.stdout, locale);
            push_stream(&mut out, Some("stderr"), &outcome.stderr, locale);
        }
    }
    out
}

fn push_stream(out: &mut String, label: Option<&str>, captured: &shell_runner::Captured, locale: Locale) {
    if captured.text.trim().is_empty() {
        return;
    }
    if let Some(label) = label {
        let _ = writeln!(out, "[{label}]");
    }
    out.push_str(captured.text.trim_end());
    out.push('\n');
    if captured.omitted_bytes > 0 {
        let _ = writeln!(
            out,
            "[{} {} bytes]",
            tr(locale, "saída cortada no meio:", "output truncated in the middle:"),
            captured.omitted_bytes
        );
    }
}
