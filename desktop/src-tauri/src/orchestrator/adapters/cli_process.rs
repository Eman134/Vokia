use std::process::{Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdout, Command};
use tokio::time::timeout;

use super::isolation::executed_tool;
use crate::claude::{
    classify_provider_error, cli_message, kill_process_tree, timeout_for, Access, ClaudeError,
};
use crate::orchestrator::session_pool::NO_PID;
use crate::providers::ProviderConfig;

struct ProcessTreeGuard<'a> {
    pid_slot: &'a AtomicU32,
    child_pid: Option<u32>,
}

impl ProcessTreeGuard<'_> {
    fn disarm(&mut self) {
        self.child_pid = None;
        self.pid_slot.store(NO_PID, Ordering::SeqCst);
    }
}

impl Drop for ProcessTreeGuard<'_> {
    fn drop(&mut self) {
        self.pid_slot.store(NO_PID, Ordering::SeqCst);
        if let Some(id) = self.child_pid.take() {
            kill_process_tree(id);
        }
    }
}

pub(in crate::orchestrator) async fn run_cli_process<F>(
    mut command: Command,
    access: Access<'_>,
    pid: &AtomicU32,
    stdin_input: Option<String>,
    classify: Option<(&ProviderConfig, &str)>,
    mut on_line: F,
) -> Result<Vec<u8>, ClaudeError>
where
    F: FnMut(&str),
{
    if stdin_input.is_some() {
        command.stdin(Stdio::piped());
    }
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = crate::silent_process::spawn_silent(command).map_err(ClaudeError::Spawn)?;
    let child_pid = child.id();
    pid.store(child_pid.unwrap_or(NO_PID), Ordering::SeqCst);
    let mut tree_guard = ProcessTreeGuard {
        pid_slot: pid,
        child_pid,
    };

    let limit = timeout_for(access);
    let outcome = collect_output(&mut child, &mut tree_guard, stdin_input, limit, |line| {
        on_line(line);
        reject_tool_use(access, line)
    })
    .await;
    let output = match outcome {
        Ok(output) => output,
        Err(error) => {
            drop(tree_guard);
            return Err(error);
        }
    };
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(exit_error(&output, classify))
}

const MAX_STDERR_BYTES: usize = 256 * 1024;
const STDERR_DRAIN_GRACE: Duration = Duration::from_secs(5);

// Num turno isolado a primeira ferramenta que rodar encerra o processo: a resposta já não é confiável.
fn reject_tool_use(access: Access<'_>, line: &str) -> Result<(), ClaudeError> {
    match access {
        Access::Isolated => match executed_tool(line) {
            Some(tool) => Err(ClaudeError::UnexpectedTool(tool)),
            None => Ok(()),
        },
        Access::TextOnly | Access::Project(_) => Ok(()),
    }
}

async fn collect_output<F: FnMut(&str) -> Result<(), ClaudeError>>(
    child: &mut Child,
    tree_guard: &mut ProcessTreeGuard<'_>,
    stdin_input: Option<String>,
    limit: Duration,
    on_line: F,
) -> Result<Output, ClaudeError> {
    let stdin = child.stdin.take();
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    // `stderr` roda em paralelo sem timeout de inatividade durante o turno; após `stdout` e `wait`
    // encerrarem, aplica uma graça curta para não travar caso um processo neto herde o pipe.
    let stderr_task = tokio::spawn(read_stderr(stderr));
    let ((), stdout_buf) = tokio::try_join!(
        feed_stdin(stdin, stdin_input, limit),
        read_stdout(stdout, limit, on_line),
    )?;
    let status = timeout(limit, child.wait())
        .await
        .map_err(|_| ClaudeError::Timeout(limit))?
        .map_err(ClaudeError::Spawn)?;
    // Desarma logo após `wait` colher o processo para não matar PID reutilizado durante a graça do stderr.
    tree_guard.disarm();
    let stderr_buf = match timeout(STDERR_DRAIN_GRACE, stderr_task).await {
        Ok(Ok(Ok(buf))) => buf,
        _ => Vec::new(),
    };
    Ok(Output {
        status,
        stdout: stdout_buf,
        stderr: stderr_buf,
    })
}

async fn feed_stdin(
    stdin: Option<tokio::process::ChildStdin>,
    input: Option<String>,
    limit: Duration,
) -> Result<(), ClaudeError> {
    let (Some(input), Some(mut stdin)) = (input, stdin) else {
        return Ok(());
    };
    if let Err(error) = timeout(limit, stdin.write_all(input.as_bytes()))
        .await
        .map_err(|_| ClaudeError::Timeout(limit))?
    {
        if error.kind() == std::io::ErrorKind::BrokenPipe {
            return Ok(());
        }
        return Err(ClaudeError::Spawn(error));
    }
    if let Err(error) = timeout(limit, stdin.shutdown())
        .await
        .map_err(|_| ClaudeError::Timeout(limit))?
    {
        if error.kind() == std::io::ErrorKind::BrokenPipe {
            return Ok(());
        }
        return Err(ClaudeError::Spawn(error));
    }
    Ok(())
}

async fn read_stdout<F: FnMut(&str) -> Result<(), ClaudeError>>(
    stdout: Option<ChildStdout>,
    limit: Duration,
    mut on_line: F,
) -> Result<Vec<u8>, ClaudeError> {
    let mut buf = Vec::new();
    let Some(out) = stdout else {
        return Ok(buf);
    };
    let mut lines = BufReader::new(out).lines();
    loop {
        match timeout(limit, lines.next_line()).await {
            Ok(Ok(Some(line))) => {
                on_line(&line)?;
                buf.extend_from_slice(line.as_bytes());
                buf.push(b'\n');
            }
            Ok(Ok(None)) => return Ok(buf),
            Ok(Err(error)) => return Err(ClaudeError::Spawn(error)),
            Err(_) => return Err(ClaudeError::Timeout(limit)),
        }
    }
}

async fn read_stderr(stderr: Option<ChildStderr>) -> Result<Vec<u8>, ClaudeError> {
    let mut buf = Vec::new();
    let Some(mut err) = stderr else {
        return Ok(buf);
    };
    let mut chunk = [0u8; 4096];
    loop {
        match err.read(&mut chunk).await {
            Ok(0) => return Ok(buf),
            Ok(n) => {
                if buf.len() + n > MAX_STDERR_BYTES {
                    let keep = MAX_STDERR_BYTES.saturating_sub(n);
                    let drop_count = buf.len().saturating_sub(keep);
                    if drop_count > 0 {
                        buf.drain(..drop_count);
                    }
                }
                buf.extend_from_slice(&chunk[..n]);
            }
            Err(error) => return Err(ClaudeError::Spawn(error)),
        }
    }
}

fn exit_error(output: &Output, classify: Option<(&ProviderConfig, &str)>) -> ClaudeError {
    let message = cli_message(output);
    let classified = classify.and_then(|(provider, model)| {
        classify_provider_error(
            &provider.id,
            model,
            &message,
            &provider.rate_limit_patterns,
            &provider.model_unavailable_patterns,
        )
    });
    classified.unwrap_or(ClaudeError::Exit {
        code: output.status.code(),
        message,
    })
}
