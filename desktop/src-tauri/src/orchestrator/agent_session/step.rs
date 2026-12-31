use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::claude::{TurnActivity, TurnUsage};
use crate::events::AgentState;
use crate::mcp::ExchangeOutcome;
use crate::session_key::SessionKey;

use super::step_runner::run_step;
use super::super::console::ConsoleSink;
use super::super::emit::emit_state;
use super::super::ephemeral_progress::publish_failed_turn;
use super::super::error::FlowError;
use super::super::prompts::StepPrompts;
use super::super::session_pool::ExchangeSessions;
use super::super::turns::Exchange;

pub(in crate::orchestrator) struct StepReply {
    pub(in crate::orchestrator) text: String,
    pub(in crate::orchestrator) outcome: ExchangeOutcome,
    // `activity` é a do turno inteiro; `published`, a que ainda não foi para a conversa.
    pub(in crate::orchestrator) activity: Option<TurnActivity>,
    pub(in crate::orchestrator) published: Option<TurnActivity>,
    pub(in crate::orchestrator) usage: Option<TurnUsage>,
}

pub(in crate::orchestrator) async fn ask_step(
    exchange: &Exchange<'_>,
    sessions: &mut ExchangeSessions<'_>,
    agent: &Agent,
    prompts: &StepPrompts,
) -> Result<StepReply, FlowError> {
    let Exchange {
        app,
        key,
        item_id,
        state,
        ..
    } = exchange;
    let pause = state.economy.pace_wait(agent);
    if !pause.is_zero() {
        tokio::time::sleep(pause).await;
    }
    emit_state(app, key.project_id, agent.clone(), AgentState::Thinking, *item_id)?;
    let console = ConsoleSink::new(
        app,
        SessionKey {
            project_id: key.project_id,
            agent: agent.clone(),
        },
        item_id.map(str::to_string),
    )
    .in_conversation(exchange.channel_id);
    console.started();
    auto_turn_checkpoint(exchange, agent).await;
    let result = run_step(exchange, sessions, agent, prompts, &console).await;
    if let Err(error) = &result {
        if let Some(partial) = console.take_last_activity() {
            super::super::turns::record_turn_work_steps(exchange, agent, Some(&partial), None);
        }
        publish_failed_turn(app, error, console.segment());
    }
    console.finished(&result);
    state.economy.mark_turn_end(agent);
    result.map(|reply| unposted(&console, reply))
}

// Uma mensagem no meio do turno já publicou o começo dele: o fim leva só o que veio depois.
fn unposted(console: &ConsoleSink<'_>, mut reply: StepReply) -> StepReply {
    let segment = console.segment();
    if segment.was_split() {
        let (text, activity) = segment.finish(&reply.text, reply.activity.clone().unwrap_or_default());
        reply.text = text;
        reply.published = activity;
    }
    reply
}

pub(super) async fn auto_turn_checkpoint(exchange: &Exchange<'_>, agent: &Agent) {
    let Some(item_id) = exchange.item_id else {
        return;
    };
    let project_id = exchange.key.project_id;
    let worktree_dir = {
        let db_state = exchange.app.state::<crate::db::DbState>();
        let Some(db) = db_state.db() else {
            return;
        };
        let Ok(card) = db.read_card(project_id, item_id) else {
            return;
        };
        if card.worktree_path.as_deref().is_none_or(|p| p.trim().is_empty()) {
            return;
        }
        exchange.project.dir.to_path_buf()
    };
    let card_id = item_id.to_string();
    let label = format!("antes do turno de {agent}");
    let _ = tokio::task::spawn_blocking(move || {
        let next_turn = crate::orchestrator::git_checkpoint::list_turn_checkpoints(
            &worktree_dir,
            Some(&card_id),
        )
        .map(|items| items.iter().map(|c| c.turn).max().unwrap_or(0) + 1)
        .unwrap_or(1);
        if let Err(error) = crate::orchestrator::git_checkpoint::create_turn_checkpoint(
            &worktree_dir,
            &card_id,
            next_turn,
            &label,
        ) {
            crate::diagnostics::log_warn!("Aviso: falha ao gravar checkpoint automático de {card_id}: {error}");
        }
    })
    .await;
}

pub(in crate::orchestrator) fn interrupted_error(app: &AppHandle) -> FlowError {
    FlowError::Interrupted(crate::i18n::text(
        crate::i18n::locale_from_app(app),
        "orchestrator.interruptedByUser",
    ).to_string())
}
