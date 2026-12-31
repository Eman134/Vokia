use std::collections::VecDeque;
use std::future::Future;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::activity::{ActivityParser, TurnActivity};
use super::command::{agent_command, timeout_for, Access};
use super::console::{tool_summary, ConsoleKind, ConsoleLine, ConsoleParser};
use super::control::{parse_control_request, ControlRequest, PermissionRequest, PermissionVerdict};
use super::error::ClaudeError;
use super::follow_up::FollowUp;
use super::session_cost::SessionCost;
use super::stream::{into_reply, CliResponse, RateLimits, Reply, StreamAccumulator, TurnUsage};
use super::turn_meter::TurnMeter;
use crate::mcp::{ExchangeSlot, McpSession};
use crate::steering::{next_steer, SteerInbox};
use crate::silent_process::{
    spawn_silent, SilentChild, SilentChildStderr, SilentChildStdin, SilentChildStdout,
};

const USER_MESSAGE_KIND: &str = "user";
const USER_ROLE: &str = "user";
const PIPE_MISSING: &str = "o pipe do processo não ficou disponível";
const STDERR_TAIL_LINES: usize = 5;
const STDERR_DRAIN_TIMEOUT: Duration = Duration::from_secs(2);
const SESSION_EOF: &str = "o processo encerrou antes de enviar o resultado";
const PERMISSION_PROMPT_TOOL: &str = "stdio";
const CONTROL_RESPONSE_KIND: &str = "control_response";
const DENIED_MESSAGE: &str = "O usuário negou este comando.";
const PERMISSION_WAIT_PREFIX: &str = "aguardando sua permissão: ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveTextChunk<'a> {
    Delta(&'a str),
    Block(&'a str),
}

enum StreamTextEvent {
    BlockStart,
    Delta(String),
}

fn parse_stream_text_event(line: &[u8]) -> Option<StreamTextEvent> {
    let value: serde_json::Value = serde_json::from_slice(line).ok()?;
    if value.get("type").and_then(serde_json::Value::as_str) != Some("stream_event") {
        return None;
    }
    if !value
        .get("parent_tool_use_id")
        .is_none_or(serde_json::Value::is_null)
    {
        return None;
    }
    let event = value.get("event")?;
    match event.get("type").and_then(serde_json::Value::as_str) {
        Some("content_block_start") => {
            (event.pointer("/content_block/type").and_then(serde_json::Value::as_str) == Some("text"))
                .then_some(StreamTextEvent::BlockStart)
        }
        Some("content_block_delta") => {
            if event.pointer("/delta/type").and_then(serde_json::Value::as_str) != Some("text_delta") {
                return None;
            }
            let text = event.pointer("/delta/text").and_then(serde_json::Value::as_str)?;
            (!text.is_empty()).then(|| StreamTextEvent::Delta(text.to_string()))
        }
        _ => None,
    }
}

pub struct LiveSession {
    child: SilentChild,
    stdin: SilentChildStdin,
    lines: Lines<BufReader<SilentChildStdout>>,
    session_id: Option<String>,
    timeout: Duration,
    stderr_tail: Option<JoinHandle<String>>,
    mcp: Option<McpSession>,
    cost: SessionCost,
    meter: TurnMeter,
}

impl LiveSession {
    pub fn open(
        program: &Path,
        user_args: &[String],
        role: &str,
        model: &str,
        access: Access<'_>,
        resume: Option<&str>,
        mcp: Option<McpSession>,
    ) -> Result<Self, ClaudeError> {
        let resume_id = resume.map(str::trim).filter(|s| !s.is_empty());
        let role_for_cli = if resume_id.is_some() { "" } else { role };
        let mut command = agent_command(
            program,
            user_args,
            &["-p", "--input-format", "stream-json"],
            role_for_cli,
            model,
            access,
            mcp.as_ref().and_then(McpSession::config),
        );
        command.args([
            "--include-partial-messages",
            "--permission-prompts",
            "host",
            "--permission-prompt-tool",
            PERMISSION_PROMPT_TOOL,
        ]);
        if let Some(session_id) = resume_id {
            command.args(["--resume", session_id]);
        }
        crate::orchestrator::inject_optional_vokia_env(&mut command, mcp.as_ref());
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = spawn_silent(command).map_err(ClaudeError::Spawn)?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| ClaudeError::SessionClosed(PIPE_MISSING.to_string()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ClaudeError::SessionClosed(PIPE_MISSING.to_string()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| ClaudeError::SessionClosed(PIPE_MISSING.to_string()))?;
        Ok(Self {
            child,
            stdin,
            lines: BufReader::new(stdout).lines(),
            session_id: resume.map(str::to_string),
            timeout: timeout_for(access),
            stderr_tail: Some(tokio::spawn(read_stderr_tail(stderr))),
            mcp,
            cost: SessionCost::default(),
            meter: TurnMeter::default(),
        })
    }

    pub fn exchange_slot(&self) -> Option<&ExchangeSlot> {
        self.mcp.as_ref().map(McpSession::slot)
    }

    // Consumo do turno que terminou em erro; o que deu certo já leva o uso na resposta.
    pub fn take_partial_usage(&mut self) -> Option<TurnUsage> {
        std::mem::take(&mut self.meter).partial()
    }

    pub fn session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.id()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub async fn send<D, F, O, A>(
        &mut self,
        message: &str,
        decide: D,
        observe: O,
        on_activity: A,
    ) -> Result<Reply, ClaudeError>
    where
        D: Fn(PermissionRequest) -> F,
        F: Future<Output = PermissionVerdict>,
        O: FnMut(ConsoleLine),
        A: FnMut(TurnActivity),
    {
        self.send_with_steer(message, None, decide, observe, on_activity, |_| {})
            .await
    }

    pub async fn send_with_steer<D, F, O, A, T>(
        &mut self,
        message: &str,
        inbox: Option<&mut SteerInbox>,
        decide: D,
        mut observe: O,
        mut on_activity: A,
        mut on_text: T,
    ) -> Result<Reply, ClaudeError>
    where
        D: Fn(PermissionRequest) -> F,
        F: Future<Output = PermissionVerdict>,
        O: FnMut(ConsoleLine),
        A: FnMut(TurnActivity),
        T: FnMut(LiveTextChunk<'_>),
    {
        let (response, limits, activity) = self
            .exchange(message, inbox, decide, &mut observe, &mut on_activity, &mut on_text)
            .await?;
        if !response.session_id.is_empty() {
            self.session_id = Some(response.session_id.clone());
        }
        // O acumulado avança também na falha: senão o próximo turno pagaria de novo por este.
        let turn_cost = response.reported_cost().map(|total| self.cost.turn_cost(total));
        self.meter.set_cost(turn_cost);
        let mut reply = into_reply(response, limits)?;
        reply.activity = activity;
        if let Some(usage) = reply.usage.as_mut() {
            usage.cost_usd = turn_cost;
            self.meter.stamp(usage);
        }
        Ok(reply)
    }

    async fn write_user_message(&mut self, message: &str) -> Result<(), ClaudeError> {
        let payload = serde_json::json!({
            "type": USER_MESSAGE_KIND,
            "message": { "role": USER_ROLE, "content": message },
        });
        self.stdin
            .write_all(format!("{payload}\n").as_bytes())
            .await
            .map_err(|error| ClaudeError::SessionClosed(error.to_string()))?;
        self.stdin
            .flush()
            .await
            .map_err(|error| ClaudeError::SessionClosed(error.to_string()))
    }

    async fn exchange<D, F, O, A, T>(
        &mut self,
        message: &str,
        mut inbox: Option<&mut SteerInbox>,
        decide: D,
        observe: &mut O,
        on_activity: &mut A,
        on_text: &mut T,
    ) -> Result<(CliResponse, Option<RateLimits>, TurnActivity), ClaudeError>
    where
        D: Fn(PermissionRequest) -> F,
        F: Future<Output = PermissionVerdict>,
        O: FnMut(ConsoleLine),
        A: FnMut(TurnActivity),
        T: FnMut(LiveTextChunk<'_>),
    {
        self.meter = TurnMeter::default();
        self.write_user_message(message).await?;
        let mut accumulator = StreamAccumulator::default();
        let mut console = ConsoleParser;
        let mut activity = ActivityParser::new(Instant::now());
        let mut streamed_in_block = false;
        let mut emitted_any_text = false;
        let mut pending_block_sep = false;
        let mut follow_up = FollowUp::default();
        loop {
            let line_limit = follow_up.line_limit(self.timeout);
            // O limite vale entre linhas: a espera pela decisão do usuário não conta, e um agente que segue produzindo não estoura.
            let line = tokio::select! {
                biased;
                steer = next_steer(&mut inbox) => {
                    match self.write_user_message(&steer).await {
                        Ok(()) => follow_up.steered(),
                        Err(_) => if let Some(inbox) = inbox.as_mut() { inbox.miss(&steer) },
                    }
                    continue;
                }
                next = timeout(line_limit, self.lines.next_line()) => match next {
                    Ok(line) => line.map_err(|error| ClaudeError::SessionClosed(error.to_string()))?,
                    Err(_) => match follow_up.take() {
                        Some((response, limits)) => return Ok((response, limits, activity.finish())),
                        None => return Err(ClaudeError::Timeout(self.timeout)),
                    },
                }
            };
            let Some(line) = line else {
                if let Some((response, limits)) = follow_up.take() {
                    return Ok((response, limits, activity.finish()));
                }
                return Err(ClaudeError::SessionClosed(self.closing_reason().await));
            };
            follow_up.read_line(&line);
            match parse_control_request(line.as_bytes()) {
                Some(ControlRequest::Permission(request)) => {
                    let id = request.id.clone();
                    let input = request.input.clone();
                    observe(ConsoleLine::new(
                        ConsoleKind::Permission,
                        &format!(
                            "{PERMISSION_WAIT_PREFIX}{}",
                            tool_summary(&request.tool, &request.input)
                        ),
                    ));
                    let verdict = decide(request).await;
                    self.answer_permission(&id, permission_response(verdict, input))
                        .await?;
                }
                Some(ControlRequest::Malformed(id)) => {
                    self.answer_permission(&id, permission_response(PermissionVerdict::Deny(None), serde_json::Value::Null))
                        .await?;
                }
                None => {
                    match parse_stream_text_event(line.as_bytes()) {
                        Some(StreamTextEvent::BlockStart) => {
                            pending_block_sep = emitted_any_text;
                            streamed_in_block = false;
                        }
                        Some(StreamTextEvent::Delta(delta)) => {
                            if pending_block_sep {
                                on_text(LiveTextChunk::Delta("\n\n"));
                                pending_block_sep = false;
                            }
                            on_text(LiveTextChunk::Delta(&delta));
                            streamed_in_block = true;
                            emitted_any_text = true;
                        }
                        None => {}
                    }
                    for console_line in console.lines(line.as_bytes()) {
                        if console_line.kind == ConsoleKind::Text {
                            follow_up.read_text(&console_line.text);
                            if streamed_in_block {
                                streamed_in_block = false;
                            } else {
                                on_text(LiveTextChunk::Block(&console_line.text));
                                emitted_any_text = true;
                            }
                        }
                        observe(console_line);
                    }
                    if activity.push_line(line.as_bytes(), Instant::now()) {
                        on_activity(activity.snapshot());
                    }
                    self.meter.push_line(line.as_bytes());
                    if accumulator.push_line(line.as_bytes())? {
                        let (response, limits) = std::mem::take(&mut accumulator).finish()?;
                        if let Some((response, limits)) = follow_up.close_turn(response, limits) {
                            return Ok((response, limits, activity.finish()));
                        }
                    }
                }
            }
        }
    }

    async fn closing_reason(&mut self) -> String {
        let text = self.stderr_text().await;
        match timeout(STDERR_DRAIN_TIMEOUT, self.child.wait()).await {
            Ok(Ok(status)) => match status.code() {
                Some(code) => format!("{text} (código {code})"),
                None => text,
            },
            _ => text,
        }
    }

    async fn stderr_text(&mut self) -> String {
        let Some(tail) = self.stderr_tail.take() else {
            return SESSION_EOF.to_string();
        };
        match timeout(STDERR_DRAIN_TIMEOUT, tail).await {
            Ok(Ok(text)) if !text.is_empty() => text,
            _ => SESSION_EOF.to_string(),
        }
    }

    async fn answer_permission(
        &mut self,
        request_id: &str,
        decision: serde_json::Value,
    ) -> Result<(), ClaudeError> {
        let payload = serde_json::json!({
            "type": CONTROL_RESPONSE_KIND,
            "response": { "subtype": "success", "request_id": request_id, "response": decision },
        });
        self.stdin
            .write_all(
                format!(
                    "{payload}
"
                )
                .as_bytes(),
            )
            .await
            .map_err(|error| ClaudeError::SessionClosed(error.to_string()))?;
        self.stdin
            .flush()
            .await
            .map_err(|error| ClaudeError::SessionClosed(error.to_string()))
    }

    pub async fn close(mut self, grace: Duration) {
        let pid = self.child.id();
        drop(self.stdin);
        if let Some(tail) = self.stderr_tail.take() {
            tail.abort();
        }
        if timeout(grace, self.child.wait()).await.is_err() {
            if let Some(pid) = pid {
                super::process_tree::kill_process_tree(pid);
            }
            let _ = self.child.kill().await;
            let _ = self.child.wait().await;
        }
    }
}

fn permission_response(verdict: PermissionVerdict, input: serde_json::Value) -> serde_json::Value {
    match verdict {
        PermissionVerdict::Allow => serde_json::json!({ "behavior": "allow", "updatedInput": input }),
        PermissionVerdict::Deny(Some(reason)) => {
            serde_json::json!({ "behavior": "deny", "message": format!("{DENIED_MESSAGE} Motivo: {reason}") })
        }
        PermissionVerdict::Deny(None) => serde_json::json!({ "behavior": "deny", "message": DENIED_MESSAGE }),
    }
}

// Sem leitor contínuo o stderr cheio travaria o processo no meio de uma resposta.
async fn read_stderr_tail(stderr: SilentChildStderr) -> String {
    let mut lines = BufReader::new(stderr).lines();
    let mut tail = VecDeque::with_capacity(STDERR_TAIL_LINES);
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        if tail.len() == STDERR_TAIL_LINES {
            tail.pop_front();
        }
        tail.push_back(line);
    }
    Vec::from(tail).join(
        "
",
    )
}

#[cfg(test)]
mod tests {
    use super::{parse_stream_text_event, StreamTextEvent};

    #[test]
    fn parse_stream_text_event_extrai_deltas_e_ignora_subagentes() {
        let start = br#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}"#;
        assert!(matches!(parse_stream_text_event(start), Some(StreamTextEvent::BlockStart)));

        let delta = br#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Ola "}}}"#;
        match parse_stream_text_event(delta) {
            Some(StreamTextEvent::Delta(text)) => assert_eq!(text, "Ola "),
            _ => panic!("esperava Delta"),
        }

        let subagent = br#"{"type":"stream_event","parent_tool_use_id":"toolu_1","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"interno"}}}"#;
        assert!(parse_stream_text_event(subagent).is_none());
    }
}
