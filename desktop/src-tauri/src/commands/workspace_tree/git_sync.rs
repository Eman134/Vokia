use std::io;
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::time::timeout;

use super::access::WorkspaceRoot;
use super::git_repo::{trimmed_text, GitRepo};
use super::git_sync_failure::SyncFailure;
use super::git_sync_progress::{LineSplitter, SyncStage, SyncStep};
use super::repo::GitSyncActionArgs;
use crate::i18n;

pub(crate) const GIT_SYNC_PROGRESS_EVENT: &str = "git:sync-progress";
// Folga para o usuário entrar no helper de credenciais; passou disso o processo é encerrado com erro claro.
const SYNC_TIMEOUT: Duration = Duration::from_secs(300);
const READ_CHUNK_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SyncAction {
    Fetch,
    Pull,
    Push,
}

impl SyncAction {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "fetch" => Some(Self::Fetch),
            "pull" => Some(Self::Pull),
            "push" => Some(Self::Push),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Fetch => "fetch",
            Self::Pull => "pull",
            Self::Push => "push",
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SyncProgressEvent<'a> {
    project_id: i64,
    root_path: Option<&'a str>,
    action: &'a str,
    stage: SyncStage,
    percent: Option<u8>,
    remote: Option<&'a str>,
}

pub(super) async fn run_sync_action(app: &AppHandle, args: GitSyncActionArgs) -> Result<String, String> {
    let root = WorkspaceRoot::authorize(app, args.project_id, args.root_path.as_deref())?;
    let action = SyncAction::parse(&args.action).ok_or_else(|| {
        i18n::format(root.locale, "commands.workspaceTree.unsupportedSyncAction", &[("action", &args.action)])
    })?;
    let git = root.require_git()?;
    let remote = git.primary_remote().await;
    run_sync(&git, action, |step| {
        let event = SyncProgressEvent {
            project_id: args.project_id,
            root_path: args.root_path.as_deref(),
            action: action.name(),
            stage: step.stage,
            percent: step.percent,
            remote: remote.as_deref(),
        };
        let _ = app.emit(GIT_SYNC_PROGRESS_EVENT, event);
    })
    .await
}

pub(super) async fn run_sync(git: &GitRepo, action: SyncAction, mut report: impl FnMut(SyncStep)) -> Result<String, String> {
    let locale = git.locale();
    let fail = |failure: SyncFailure, detail: &str| failure.message(locale, action.name(), detail);
    let git_args = sync_args(git, action).await.map_err(|failure| fail(failure, ""))?;
    let refs: Vec<&str> = git_args.iter().map(String::as_str).collect();

    report(SyncStep::connecting());
    let mut captured: Vec<String> = Vec::new();
    let mut last_step: Option<SyncStep> = None;
    let on_line = |line: &str| match SyncStep::parse(line) {
        Some(step) => {
            if last_step != Some(step) {
                last_step = Some(step);
                report(step);
            }
            if step.stage == SyncStage::Remote {
                captured.push(line.trim().to_string());
            }
        }
        None => captured.push(line.trim().to_string()),
    };
    let outcome = timeout(SYNC_TIMEOUT, run_streaming(git.command(&refs), on_line)).await;
    let outcome = match outcome {
        Err(_) => return Err(git.timed_out(action.name())),
        Ok(result) => result.map_err(|error| error.to_string())?,
    };
    let stderr = captured.join("\n");
    if outcome.success {
        let stdout = trimmed_text(&outcome.stdout);
        return Ok(if stdout.is_empty() { stderr } else { stdout });
    }
    Err(fail(SyncFailure::classify(&stderr), &stderr))
}

// Sem upstream o pull não tem de onde puxar e o push publica a branch (como o "Publish branch" do GitHub Desktop).
async fn sync_args(git: &GitRepo, action: SyncAction) -> Result<Vec<String>, SyncFailure> {
    let has_upstream = git.has_upstream().await;
    let args: &[&str] = match action {
        SyncAction::Fetch => &["fetch", "--prune", "--progress"],
        SyncAction::Pull if has_upstream => &["pull", "--ff-only", "--progress"],
        SyncAction::Pull => return Err(SyncFailure::NoUpstream),
        SyncAction::Push if has_upstream => &["push", "--progress"],
        SyncAction::Push => {
            let remote = git.primary_remote().await.ok_or(SyncFailure::NoRemote)?;
            return Ok(["push", "--progress", "-u", &remote, "HEAD"].map(String::from).to_vec());
        }
    };
    Ok(args.iter().map(|arg| arg.to_string()).collect())
}

struct StreamOutcome {
    success: bool,
    stdout: Vec<u8>,
}

async fn run_streaming(mut command: Command, on_line: impl FnMut(&str)) -> io::Result<StreamOutcome> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().ok_or_else(|| io::Error::other("stdout"))?;
    let stderr = child.stderr.take().ok_or_else(|| io::Error::other("stderr"))?;
    let stdout_task = tokio::spawn(read_all(stdout));
    read_lines(stderr, on_line).await?;
    let status = child.wait().await?;
    Ok(StreamOutcome { success: status.success(), stdout: stdout_task.await.unwrap_or_default() })
}

async fn read_all(mut reader: impl AsyncRead + Unpin) -> Vec<u8> {
    let mut buffer = Vec::new();
    let _ = reader.read_to_end(&mut buffer).await;
    buffer
}

async fn read_lines(mut reader: impl AsyncRead + Unpin, mut on_line: impl FnMut(&str)) -> io::Result<()> {
    let mut splitter = LineSplitter::default();
    let mut chunk = [0u8; READ_CHUNK_BYTES];
    loop {
        let read = reader.read(&mut chunk).await?;
        if read == 0 {
            splitter.finish(&mut on_line);
            return Ok(());
        }
        splitter.feed(&chunk[..read], &mut on_line);
    }
}
