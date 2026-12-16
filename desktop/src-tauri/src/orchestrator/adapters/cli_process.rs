use std::process::{Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdout, Command};
use tokio::time::timeout;

use crate::claude::{
    classify_provider_error, cli_message, kill_process_tree, timeout_for, Access, ClaudeError,
};
use crate::orchestrator::session_pool::NO_PID;
use crate::providers::ProviderConfig;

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
    command.stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = crate::silent_process::spawn_silent(command).map_err(ClaudeError::Spawn)?;
    let child_pid = child.id();
    pid.store(child_pid.unwrap_or(NO_PID), Ordering::SeqCst);

    let limit = timeout_for(access);
    let outcome = collect_output(&mut child, stdin_input, limit, &mut on_line).await;
    pid.store(NO_PID, Ordering::SeqCst);
    let output = match outcome {
        Ok(output) => output,
        Err(error) => {
            if let Some(id) = child_pid {
                kill_process_tree(id);
            }
            return Err(error);
        }
    };
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(exit_error(&output, classify))
}

async fn collect_output<F: FnMut(&str)>(
    child: &mut Child,
    stdin_input: Option<String>,
    limit: Duration,
    on_line: &mut F,
) -> Result<Output, ClaudeError> {
    feed_stdin(child, stdin_input).await?;
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let (stdout_buf, stderr_buf) =
        tokio::try_join!(read_stdout(stdout, limit, on_line), read_stderr(stderr))?;
    let status = timeout(limit, child.wait())
        .await
        .map_err(|_| ClaudeError::Timeout(limit))?
        .map_err(ClaudeError::Spawn)?;
    Ok(Output {
        status,
        stdout: stdout_buf,
        stderr: stderr_buf,
    })
}

async fn feed_stdin(child: &mut Child, input: Option<String>) -> Result<(), ClaudeError> {
    let stdin = child.stdin.take();
    let (Some(input), Some(mut stdin)) = (input, stdin) else {
        return Ok(());
    };
    stdin
        .write_all(input.as_bytes())
        .await
        .map_err(ClaudeError::Spawn)?;
    stdin.shutdown().await.map_err(ClaudeError::Spawn)
}

async fn read_stdout<F: FnMut(&str)>(
    stdout: Option<ChildStdout>,
    limit: Duration,
    on_line: &mut F,
) -> Result<Vec<u8>, ClaudeError> {
    let mut buf = Vec::new();
    let Some(out) = stdout else {
        return Ok(buf);
    };
    let mut lines = BufReader::new(out).lines();
    loop {
        match timeout(limit, lines.next_line()).await {
            Ok(Ok(Some(line))) => {
                on_line(&line);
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
    if let Some(mut err) = stderr {
        err.read_to_end(&mut buf)
            .await
            .map_err(ClaudeError::Spawn)?;
    }
    Ok(buf)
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
