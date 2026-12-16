use std::path::Path;
use std::sync::atomic::AtomicU32;

use super::command::{build_command_with_resume, build_stdin_content};
use super::live::LiveTurn;
use super::stream::parse_stream_output_with_provider;
use crate::claude::{Access, ClaudeError, Reply};
use crate::mcp::McpSession;
use crate::orchestrator::adapters::{inject_vokia_cli_env, run_cli_process, ConsoleSink};
use crate::providers::ProviderConfig;

#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) async fn run_turn(
    program: &Path,
    user_args: &[String],
    role: &str,
    model: &str,
    access: Access<'_>,
    message: &str,
    pid: &AtomicU32,
    provider: &ProviderConfig,
    vokia_cli: Option<(&McpSession, &Path)>,
    resume_conversation: Option<&str>,
    console: &ConsoleSink<'_>,
) -> Result<Reply, ClaudeError> {
    let mut command = build_command_with_resume(
        program,
        user_args,
        role,
        model,
        access,
        message,
        resume_conversation,
    );
    if let Some((session, cli_path)) = vokia_cli {
        inject_vokia_cli_env(&mut command, session, cli_path);
    }
    // O agy exige o valor colado ("-p=") e, com stream-json, lê uma mensagem NDJSON por linha no stdin.
    let content = build_stdin_content(role, message, resume_conversation);
    let prompt = format!(
        "{}\n",
        serde_json::json!({"event": "user", "message": {"content": content}})
    );
    let mut live = LiveTurn::new(console);
    let stdout = run_cli_process(
        command,
        access,
        pid,
        Some(prompt),
        Some((provider, model)),
        |line| live.on_line(line),
    )
    .await?;
    let mut reply = parse_stream_output_with_provider(&stdout, Some(provider), model)?;
    live.activity.current_step_label = None;
    reply.activity = live.activity;
    Ok(reply)
}
