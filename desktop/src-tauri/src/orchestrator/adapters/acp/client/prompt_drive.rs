use std::time::Instant;

use serde_json::Value as Json;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::events::AgentChildNode;
use crate::orchestrator::adapters::ConsoleSink;
use crate::steering::{next_steer, SteerInbox};

use super::super::terminal::TerminalOutputUpdate;
use super::super::transport::TransportError;
use super::background::{
    collect_agent_children, should_extend_idle_deadline, BACKGROUND_RECHECK_INTERVAL,
    CHILDREN_POLL_INTERVAL,
};
use super::control::steer_acp_session;
use super::incoming::PromptCollector;
use super::prompt::PromptContext;
use super::session::{drain_incoming, AcpSessionHandle};

const PROMPT_METHOD: &str = "session/prompt";

// Saídas que os terminais e as esperas em segundo plano devolvem enquanto o prompt corre.
pub(super) struct PromptChannels {
    pub(super) terminal_rx: UnboundedReceiver<TerminalOutputUpdate>,
    pub(super) wait_done_rx: UnboundedReceiver<(Json, Json)>,
}

// Subagentes mostrados na tela: só republica quando a lista muda e limpa ao fim do prompt.
#[derive(Default)]
struct ChildrenWatch {
    last: Vec<AgentChildNode>,
    ticks: u64,
}

impl ChildrenWatch {
    async fn poll(
        &mut self,
        handle: &AcpSessionHandle,
        session_id: &str,
        console: &ConsoleSink<'_>,
    ) {
        self.ticks += 1;
        // Listar as sessões custa uma chamada a mais: entra em tique sim, tique não.
        let include_sessions = self.ticks % 2 == 1;
        let next =
            collect_agent_children(handle, &handle.transport, session_id, include_sessions).await;
        if next != self.last {
            self.last = next.clone();
            console.children(next);
        }
    }

    fn clear(&self, console: Option<&ConsoleSink<'_>>) {
        if let (false, Some(c)) = (self.last.is_empty(), console) {
            c.children(Vec::new());
        }
    }
}

// Espera a resposta do prompt atendendo o que o agente pede no caminho; silêncio além do limite encerra,
// salvo quando há trabalho em segundo plano que ainda justifica esperar.
pub(super) async fn drive_prompt(
    handle: &AcpSessionHandle,
    collector: &mut PromptCollector,
    channels: &mut PromptChannels,
    params: Json,
    ctx: PromptContext<'_>,
    mut inbox: Option<&mut SteerInbox>,
) -> Result<Json, TransportError> {
    let transport = &handle.transport;
    tokio::task::yield_now().await;
    drain_incoming(transport);
    let mut reply = transport.start_request(PROMPT_METHOD, params).await?;
    let prompt_started = Instant::now();
    let mut children = ChildrenWatch::default();
    let mut children_interval = tokio::time::interval(CHILDREN_POLL_INTERVAL);
    children_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let idle_deadline = tokio::time::sleep(ctx.limit);
    tokio::pin!(idle_deadline);

    let result = loop {
        tokio::select! {
            res = reply.wait() => break res,
            steer = next_steer(&mut inbox) => {
                let delivered = steer_acp_session(handle, &steer).await;
                if let (false, Some(inbox)) = (matches!(delivered, Ok(true)), inbox.as_mut()) {
                    inbox.miss(&steer);
                }
            }
            _ = &mut idle_deadline => {
                if should_extend_idle_deadline(handle, transport, &collector.activity, prompt_started).await {
                    idle_deadline.as_mut().reset(tokio::time::Instant::now() + BACKGROUND_RECHECK_INTERVAL);
                    continue;
                }
                break Err(TransportError::Timeout(ctx.limit));
            }
            _ = children_interval.tick(), if ctx.console.is_some() => {
                if let Some(console) = ctx.console {
                    children.poll(handle, &handle.session_id, console).await;
                }
            }
            incoming = transport.recv_incoming() => {
                // Canal fechado é processo encerrado: a resposta já chegou ou já foi dada como falha.
                let Some(msg) = incoming else {
                    break reply.wait().await;
                };
                idle_deadline.as_mut().reset(tokio::time::Instant::now() + ctx.limit);
                collector.handle(transport, msg, ctx).await;
            }
            Some(update) = channels.terminal_rx.recv() => {
                idle_deadline.as_mut().reset(tokio::time::Instant::now() + ctx.limit);
                collector.on_terminal_output(update, ctx.console);
            }
            Some((id, res)) = channels.wait_done_rx.recv() => {
                let _ = transport.respond(id, res).await;
            }
        }
    };
    children.clear(ctx.console);
    result
}
