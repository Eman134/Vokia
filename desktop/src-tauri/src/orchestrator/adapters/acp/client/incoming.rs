use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{json, Value as Json};
use tokio::sync::mpsc::UnboundedSender;

use crate::claude::{Access, TurnActivity, TurnUsage};
use crate::orchestrator::adapters::ConsoleSink;
use crate::orchestrator::turn_plan::plan_from_acp_notification;
use crate::orchestrator::work_steps::WorkStepCollector;
use crate::permissions::PermissionGate;

use super::super::terminal::{wait_for_terminal_exit, AcpTerminalManager, TerminalOutputUpdate};
use super::super::transport::{AcpTransport, IncomingRpc};
use super::permissions::handle_permission_request;
use super::prompt::PromptContext;
use super::tool_updates::{
    apply_terminal_output_update, apply_tool_call_update, record_terminal_link,
};
use super::usage::{extract_content_text, extract_usage_from_result};

const SESSION_UPDATE_METHOD: &str = "session/update";
const RESPONDING_LABEL: &str = "Respondendo…";
const REASONING_LABEL: &str = "Raciocinando…";
// Piso do tempo atribuído a um passo e intervalo mínimo entre atualizações ao vivo do mesmo rótulo.
const MIN_STEP_ELAPSED_MS: u64 = 50;
const LIVE_REFRESH_MS: u64 = 350;
const JSONRPC_METHOD_NOT_FOUND: i64 = -32601;

// Tudo o que um prompt acumula até a resposta final: texto, atividade, passos e os terminais que o agente pediu.
pub(super) struct PromptCollector {
    pub(super) text: String,
    pub(super) activity: TurnActivity,
    tool_index: HashMap<String, usize>,
    pub(super) work_steps: WorkStepCollector,
    last_at: Instant,
    pub(super) usage: Option<TurnUsage>,
    terminals: AcpTerminalManager,
    tool_terminal_map: HashMap<String, String>,
    wait_done_tx: UnboundedSender<(Json, Json)>,
}

impl PromptCollector {
    pub(super) fn new(
        cwd: PathBuf,
        terminal_tx: UnboundedSender<TerminalOutputUpdate>,
        wait_done_tx: UnboundedSender<(Json, Json)>,
    ) -> Self {
        Self {
            text: String::new(),
            activity: TurnActivity::default(),
            tool_index: HashMap::new(),
            work_steps: WorkStepCollector::new(),
            last_at: Instant::now(),
            usage: None,
            terminals: AcpTerminalManager::new(cwd, terminal_tx),
            tool_terminal_map: HashMap::new(),
            wait_done_tx,
        }
    }

    pub(super) async fn handle(
        &mut self,
        transport: &AcpTransport,
        msg: IncomingRpc,
        ctx: PromptContext<'_>,
    ) {
        match msg {
            IncomingRpc::Notification { method, params } if method == SESSION_UPDATE_METHOD => {
                self.on_session_update(params, ctx.console);
            }
            IncomingRpc::Notification { .. } => {}
            IncomingRpc::Request { id, method, params } => {
                self.on_request(transport, id, &method, &params, ctx.access, ctx.gate)
                    .await;
            }
        }
    }

    pub(super) fn on_terminal_output(
        &mut self,
        update: TerminalOutputUpdate,
        console: Option<&ConsoleSink<'_>>,
    ) {
        apply_terminal_output_update(
            update,
            &self.tool_terminal_map,
            &mut self.activity,
            &mut self.tool_index,
            console,
        );
    }

    fn on_session_update(&mut self, params: Json, console: Option<&ConsoleSink<'_>>) {
        let now = Instant::now();
        let elapsed_ms = (now.saturating_duration_since(self.last_at).as_millis() as u64)
            .max(MIN_STEP_ELAPSED_MS);
        self.last_at = now;

        let update = params.get("update").unwrap_or(&params);
        let kind = update
            .get("sessionUpdate")
            .or_else(|| update.get("session_update"))
            .or_else(|| update.get("type"))
            .and_then(Json::as_str)
            .unwrap_or("");
        // Evita alocar envelope JSON e varrer plano a cada chunk de texto/pensamento.
        if !matches!(kind, "agent_message_chunk" | "agent_thought_chunk") {
            let envelope = json!({ "method": SESSION_UPDATE_METHOD, "params": &params });
            if let Some(plan) = plan_from_acp_notification(&envelope) {
                self.activity.plan = (!plan.is_empty()).then_some(plan.clone());
                if let Some(c) = console {
                    c.turn_plan(plan);
                    c.live_activity(self.activity.clone());
                }
                return;
            }
        }
        match kind {
            "agent_message_chunk" => self.on_message_chunk(update, elapsed_ms, console),
            "agent_thought_chunk" => self.on_thought_chunk(update, elapsed_ms, console),
            "tool_call" | "tool_call_update" => {
                record_terminal_link(update, &mut self.tool_terminal_map);
                apply_tool_call_update(
                    update,
                    &mut self.activity,
                    &mut self.tool_index,
                    &mut self.work_steps,
                );
                self.publish(console);
            }
            "usage_update" => {
                if let Some(usage) = extract_usage_from_result(update, None, "") {
                    self.usage = Some(usage);
                }
            }
            _ => {}
        }
    }

    fn on_message_chunk(
        &mut self,
        update: &Json,
        elapsed_ms: u64,
        console: Option<&ConsoleSink<'_>>,
    ) {
        let Some(chunk) = extract_content_text(update) else {
            return;
        };
        self.text.push_str(&chunk);
        if let Some(c) = console {
            c.reply_delta(&chunk);
        }
        let label_changed = self.activity.current_step_label.as_deref() != Some(RESPONDING_LABEL);
        if label_changed || elapsed_ms >= LIVE_REFRESH_MS {
            self.activity.current_step_label = Some(RESPONDING_LABEL.to_string());
            self.publish(console);
        }
    }

    fn on_thought_chunk(
        &mut self,
        update: &Json,
        elapsed_ms: u64,
        console: Option<&ConsoleSink<'_>>,
    ) {
        let activity = &mut self.activity;
        if let Some(chunk) = extract_content_text(update) {
            match &mut activity.thinking_text {
                Some(existing) => existing.push_str(&chunk),
                None => activity.thinking_text = Some(chunk),
            }
        }
        activity.thinking_ms = Some(activity.thinking_ms.unwrap_or(0).saturating_add(elapsed_ms));
        if activity.current_step_label.is_none() {
            activity.current_step_label = Some(REASONING_LABEL.to_string());
        }
        self.publish(console);
    }

    fn publish(&self, console: Option<&ConsoleSink<'_>>) {
        if let Some(c) = console {
            c.live_activity(self.activity.clone());
        }
    }

    async fn on_request(
        &mut self,
        transport: &AcpTransport,
        id: Json,
        method: &str,
        params: &Json,
        access: Access<'_>,
        gate: Option<&PermissionGate<'_>>,
    ) {
        let result = match method {
            "session/request_permission" => {
                Ok(handle_permission_request(params, access, gate).await)
            }
            "terminal/create" => self.terminals.create(params),
            "terminal/output" => self.terminals.output(params),
            "terminal/kill" => self.terminals.kill(params),
            "terminal/release" => self.terminals.release(params),
            "terminal/wait_for_exit" => match self.terminals.wait_target(params) {
                // A espera pode durar o comando inteiro: responde em segundo plano para não travar o prompt.
                Ok((buf, notify)) => {
                    let tx = self.wait_done_tx.clone();
                    tokio::spawn(async move {
                        let res = wait_for_terminal_exit(buf, notify).await;
                        let _ = tx.send((id, res));
                    });
                    return;
                }
                Err(error) => Err(error),
            },
            _ => Err((
                JSONRPC_METHOD_NOT_FOUND,
                format!("método não suportado: {method}"),
            )),
        };
        let _ = match result {
            Ok(res) => transport.respond(id, res).await,
            Err((code, msg)) => transport.respond_error(id, code, &msg).await,
        };
    }
}
