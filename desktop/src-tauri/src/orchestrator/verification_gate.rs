use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::projects::worktree::cargo_target_env;
use crate::shell_runner::{self, Ending, DEFAULT_TIMEOUT};

const TAIL_MAX_CHARS: usize = 2_400;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GateCommandResult {
    pub command: String,
    pub passed: bool,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub duration_ms: u64,
    pub output_tail: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GateReport {
    pub passed: bool,
    pub skipped: bool,
    pub max_attempts: i64,
    pub results: Vec<GateCommandResult>,
    pub summary: String,
    pub failure_tail: Option<String>,
}

pub(crate) fn parse_commands(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

fn tail_text(stdout: &str, stderr: &str) -> String {
    let combined = match (stdout.trim(), stderr.trim()) {
        ("", "") => String::new(),
        (out, "") => out.to_string(),
        ("", err) => err.to_string(),
        (out, err) => format!("{out}\n--- stderr ---\n{err}"),
    };
    let len = combined.chars().count();
    if len <= TAIL_MAX_CHARS {
        combined
    } else {
        let skip = len - TAIL_MAX_CHARS;
        let tail: String = combined.chars().skip(skip).collect();
        format!("…{tail}")
    }
}

pub async fn run_gate(
    dir: &Path,
    commands: &[String],
    extra_env: &[(String, String)],
    timeout: Duration,
    max_attempts: i64,
) -> GateReport {
    if commands.is_empty() {
        return GateReport {
            passed: true,
            skipped: true,
            max_attempts,
            results: Vec::new(),
            summary: String::new(),
            failure_tail: None,
        };
    }

    let mut results = Vec::with_capacity(commands.len());
    for command in commands {
        match shell_runner::run_with_env(dir, command, timeout, extra_env).await {
            Ok(outcome) => {
                let duration_ms = outcome.elapsed.as_millis() as u64;
                let (passed, exit_code, timed_out) = match outcome.ending {
                    Ending::Exited(status) => (status.success(), status.code(), false),
                    Ending::TimedOut => (false, None, true),
                };
                let output_tail = tail_text(&outcome.stdout.text, &outcome.stderr.text);
                results.push(GateCommandResult {
                    command: command.clone(),
                    passed,
                    exit_code,
                    timed_out,
                    duration_ms,
                    output_tail: output_tail.clone(),
                });
                if !passed {
                    let reason = if timed_out {
                        format!("Verification Gate: `{command}` excedeu o tempo limite ({} ms).", duration_ms)
                    } else {
                        format!(
                            "Verification Gate: `{command}` falhou (exit {:?}, {} ms).\n{}",
                            exit_code, duration_ms, output_tail
                        )
                    };
                    let summary = format_summary(&results);
                    return GateReport {
                        passed: false,
                        skipped: false,
                        max_attempts,
                        results,
                        summary,
                        failure_tail: Some(reason),
                    };
                }
            }
            Err(error) => {
                let msg = format!("Verification Gate: falha ao executar `{command}`: {error:?}");
                results.push(GateCommandResult {
                    command: command.clone(),
                    passed: false,
                    exit_code: None,
                    timed_out: false,
                    duration_ms: 0,
                    output_tail: msg.clone(),
                });
                let summary = format_summary(&results);
                return GateReport {
                    passed: false,
                    skipped: false,
                    max_attempts,
                    results,
                    summary,
                    failure_tail: Some(msg),
                };
            }
        }
    }

    let summary = format_summary(&results);
    GateReport {
        passed: true,
        skipped: false,
        max_attempts,
        results,
        summary,
        failure_tail: None,
    }
}

fn format_summary(results: &[GateCommandResult]) -> String {
    results
        .iter()
        .map(|r| {
            let status = if r.passed {
                "ok (0)".to_string()
            } else if r.timed_out {
                "timeout".to_string()
            } else {
                format!("erro ({:?})", r.exit_code)
            };
            format!("{} [{} · {} ms]", r.command, status, r.duration_ms)
        })
        .collect::<Vec<_>>()
        .join("; ")
}

pub async fn run_for_project(
    app: &AppHandle,
    project_id: i64,
    card_id: Option<&str>,
) -> Result<GateReport, String> {
    let (dir, commands, extra_env, max_attempts) = {
        let db_state = app.state::<DbState>();
        let db = db_state.require().map_err(|e| e.to_string())?;
        let project = db.project(project_id).map_err(|e| e.to_string())?;
        let commands = parse_commands(project.verification_commands.as_deref());
        let project_dir = PathBuf::from(project.path.trim());
        let target_dir = card_id
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .and_then(|id| db.read_card(project_id, id).ok())
            .and_then(|card| card.worktree_path)
            .map(PathBuf::from)
            .filter(|path| path.is_dir())
            .unwrap_or_else(|| project_dir.clone());
        let extra_env: Vec<(String, String)> =
            cargo_target_env(&project_dir, project.worktree_cache_rust)
                .into_iter()
                .collect();
        (
            target_dir,
            commands,
            extra_env,
            project.verification_max_attempts.max(1),
        )
    };
    Ok(run_gate(&dir, &commands, &extra_env, DEFAULT_TIMEOUT, max_attempts).await)
}

pub fn run_for_project_blocking(
    app: &AppHandle,
    project_id: i64,
    card_id: Option<&str>,
) -> Result<GateReport, String> {
    let app = app.clone();
    let card = card_id.map(str::to_string);
    std::thread::spawn(move || {
        tauri::async_runtime::block_on(run_for_project(&app, project_id, card.as_deref()))
    })
    .join()
    .map_err(|_| "Falha interna ao aguardar Verification Gate.".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_commands_ignores_empty_and_comments() {
        let parsed = parse_commands(Some("\n# comment\n  npm run typecheck  \n\ncargo test\n"));
        assert_eq!(parsed, vec!["npm run typecheck", "cargo test"]);
    }

    #[test]
    fn run_gate_passes_and_fails_with_tail() {
        let dir = crate::test_dirs::temp_dir();
        let rt = tokio::runtime::Runtime::new().unwrap();

        let skipped = rt.block_on(run_gate(&dir, &[], &[], Duration::from_secs(5), 3));
        assert!(skipped.passed && skipped.skipped);

        let ok = rt.block_on(run_gate(
            &dir,
            &["echo gate-ok".to_string()],
            &[],
            Duration::from_secs(5),
            3,
        ));
        assert!(ok.passed && !ok.skipped);
        assert_eq!(ok.results.len(), 1);
        assert!(ok.summary.contains("echo gate-ok"));

        let fail = rt.block_on(run_gate(
            &dir,
            &["echo first-ok".to_string(), "exit 2".to_string()],
            &[],
            Duration::from_secs(5),
            3,
        ));
        assert!(!fail.passed);
        assert_eq!(fail.results.len(), 2);
        assert!(fail.failure_tail.as_deref().unwrap_or("").contains("exit 2"));
    }
}
