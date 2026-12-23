use std::time::Instant;

use tauri::{AppHandle, Manager};

use crate::agents::{Agent, Team};
use crate::claude::{ProjectAccess, TurnActivity, TurnUsage};
use crate::events::{AgentState, Speaker, VokiaEvent};
use crate::mcp::McpState;
use crate::orchestration::{instances, policy};
use crate::providers::ToolTransport;
use crate::session_key::SessionKey;
use crate::state::AppState;
use crate::task::{Change, TaskOutcome};

use super::super::adapters::resolve_vokia_cli_path;
use super::super::agent_session::{ask_step, StepReply};
use super::super::emit::{emit, emit_backlog_changed, emit_message, emit_state, set_agent_channel};
use super::super::error::FlowError;
use super::super::fallback::effective_tool_transport_for;
use super::super::plan_approval;
use super::super::project_context::{load_project, project_context, project_dir_of, scan_structure};
use super::super::prompts::{StepPrompts, ToolPromptMode};
use super::super::session_pool::ExchangeSessions;
use super::super::text_fallback::{read_reply, TextContext, TextReply};
use super::super::turns::{
    open_decision, record_turn_artifact_exchange, record_turn_usage, record_turn_work_steps, with_cache, Exchange,
};
use super::super::validation;
use super::batch::{announce_batch, base_agent, batch_task, mark_flow_end, with_batch};
use super::exchange::report_step_error;
use super::lifecycle::load_orchestration;
use super::replica_delegation::ReplicaDelegations;
use super::rules::{limit_decision, parallel_definition};
use super::workspace::{attachments_dir, working_dir};

pub(super) struct ParallelReply {
    pub(super) text: String,
    pub(super) activity: Option<TurnActivity>,
    pub(super) usage: Option<TurnUsage>,
}

// Delegação paralela: a instância responde ao pedido uma vez. Não interpreta nem abre tarefa do projeto, então a tarefa do líder fica intacta.
#[allow(clippy::too_many_arguments)]
pub(super) async fn run_parallel_item(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    request: &str,
    item_id: Option<&str>,
    channel_id: Option<i64>,
    run_id: Option<u64>,
    batch: Option<u64>,
    team: &Team,
) -> Result<(TaskOutcome, ParallelReply), FlowError> {
    emit(
        app,
        VokiaEvent::AgentNamed {
            project_id: key.project_id,
            agent: key.agent.clone(),
            name: instances::display_name(team, &key.agent),
        },
    )?;
    set_agent_channel(app, key.project_id, &key.agent, item_id, channel_id);
    emit_state(app, key.project_id, key.agent.clone(), AgentState::Sending, item_id)?;
    if let Some(id) = batch {
        with_batch(state, id, |open| open.started.push(key.agent.clone()));
        announce_batch(app, state, id);
    }
    let project = load_project(app, key.project_id)?;
    let project_dir = project_dir_of(&project)?;
    let attachments_dir = attachments_dir(app, key.project_id)?;
    let context = if item_id.is_some() {
        project_context(&project, None)
    } else {
        let tree = scan_structure(&project_dir).await;
        project_context(&project, tree.as_ref())
    };
    let orchestration = load_orchestration(app)?;
    let working = working_dir(app, state, key.project_id, item_id, orchestration.as_ref(), &project_dir, true, batch).await?;
    let (objective, variables) = batch_task(state, batch).unwrap_or_else(|| (request.to_string(), Vec::new()));
    let definition = parallel_definition(&key.agent, objective, variables);
    let exchange = Exchange {
        app,
        state,
        project: ProjectAccess {
            dir: &working,
            attachments: &attachments_dir,
            extra_dirs: &[],
            level: project.permission_level,
            builtin_tools: true,
        },
        project_context: &context,
        request,
        user_request: None,
        item_id,
        channel_id,
        key: key.clone(),
        definition: &definition,
        team,
        orchestration: orchestration.as_ref(),
        run_id,
        reply_to: None,
    };
    let mut sessions = ExchangeSessions::per_step(&state.sessions, key.project_id);
    let result = answer_once(&exchange, &mut sessions, batch).await;
    sessions.release().await;
    result.map(|reply| (TaskOutcome::Finished, reply))
}

fn tool_mode_for(exchange: &Exchange<'_>, agent: &Agent) -> ToolPromptMode {
    if exchange.app.state::<McpState>().server().is_none() {
        return ToolPromptMode::None;
    }
    let transport = effective_tool_transport_for(
        exchange.app,
        exchange.state,
        exchange.team,
        agent,
        Some(exchange.project.level),
    );
    match transport {
        ToolTransport::McpNative => ToolPromptMode::Mcp,
        ToolTransport::VokiaCli if resolve_vokia_cli_path().is_some() => ToolPromptMode::VokiaCli,
        ToolTransport::VokiaCli | ToolTransport::None => ToolPromptMode::None,
    }
}

async fn ask_replica(
    exchange: &Exchange<'_>,
    sessions: &mut ExchangeSessions<'_>,
    agent: &Agent,
    tool_mode: ToolPromptMode,
) -> Result<StepReply, FlowError> {
    let project_id = exchange.key.project_id;
    let card = exchange.card_context();
    let locale = crate::i18n::locale_from_app(exchange.app);
    let (opening_note, follow_up_note) =
        plan_approval::mode_notes(exchange.app, project_id, tool_mode, locale);
    let prompts = with_cache(exchange.state, project_id, |cache| {
        Ok(StepPrompts::build(
            cache,
            exchange.definition,
            agent,
            exchange.request,
            tool_mode,
            card.as_deref(),
            locale,
        ))
    })?
    .with_mode_notes(opening_note, follow_up_note)
    .with_current_card(exchange.current_card_pointer().as_deref());
    let turn_started = Instant::now();
    let mut reply = ask_step(exchange, sessions, agent, &prompts)
        .await
        .inspect_err(|error| report_step_error(exchange.app, project_id, agent, exchange.scope(), error))?;
    let turn_duration_ms = turn_started.elapsed().as_millis() as u64;
    if let Some(turn_usage) = reply.usage.as_mut() {
        turn_usage.duration_ms = Some(turn_duration_ms);
        record_turn_usage(exchange, agent, turn_usage, turn_duration_ms);
    }
    record_turn_work_steps(
        exchange,
        agent,
        reply.activity.as_ref(),
        reply.usage.as_ref().and_then(|u| u.provider.as_deref()),
    );
    Ok(reply)
}

// Resposta da réplica: as delegações dela entram no mesmo lote (a junção espera por elas); o texto vai para a junção.
async fn answer_once(
    exchange: &Exchange<'_>,
    sessions: &mut ExchangeSessions<'_>,
    batch: Option<u64>,
) -> Result<ParallelReply, FlowError> {
    let agent = exchange.key.agent.clone();
    let project_id = exchange.key.project_id;
    let tool_mode = tool_mode_for(exchange, &agent);
    let started = Instant::now();
    let StepReply {
        text: reply_text,
        outcome,
        mut activity,
        mut usage,
    } = ask_replica(exchange, sessions, &agent, tool_mode).await?;
    let batch_activity = batch.and(activity.clone());
    let batch_usage = batch.and(usage.clone());
    let TextReply {
        visible,
        decision,
        delegation,
        applied,
        cards,
        rejected,
    } = read_reply(
        tool_mode != ToolPromptMode::None,
        &TextContext {
            app: exchange.app,
            state: exchange.state,
            project_id,
            speaker: &agent,
            item_id: exchange.item_id,
            team: exchange.team,
            user_request: exchange.user_request,
        },
        &reply_text,
    )?;
    record_turn_artifact_exchange(exchange, &agent, started, exchange.request, &visible);
    let base = base_agent(&agent);
    if cards.changed {
        emit_backlog_changed(exchange.app, project_id)?;
    }
    // Decisões, propostas e confirmações da réplica entram no registro da tarefa, como no líder.
    if let Some(decision) = outcome.decision.or(decision) {
        open_decision(exchange.app, exchange.state, &agent, project_id, exchange.item_id, exchange.request, decision)?;
    }
    let shown = match outcome.proposal {
        Some(proposal) => {
            emit_message(
                exchange.app,
                project_id,
                Speaker::from(agent.clone()),
                Speaker::User,
                &visible,
                exchange.scope(),
                None,
                Some(proposal),
                usage.clone(),
            )?;
            String::new()
        }
        None => visible,
    };
    let limited = register_replica_turn(exchange, &agent, &base, batch)?;
    let mut notes = rejected;
    // Mesma regra do líder: o que a réplica alterou (MCP ou texto) entra na tarefa e no que volta ao lote.
    let accepted: Vec<Change> = outcome.variables.accepted.into_iter().chain(applied.accepted).collect();
    let mut delegations = ReplicaDelegations {
        exchange,
        agent: &agent,
        base: &base,
        batch,
        notes: &mut notes,
        activity: &mut activity,
        usage: &mut usage,
    };
    let requested = delegations.split_notices(outcome.delegations, delegation)?;
    let dispatched_any = delegations.dispatch(requested, limited)?;
    let mut parts = vec![shown];
    parts.extend(accepted.iter().filter_map(Change::feed));
    parts.extend(outcome.confirmations);
    parts.extend(cards.confirmations);
    parts.extend(notes);
    let text = parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    match batch {
        Some(id) => announce_batch(exchange.app, exchange.state, id),
        None => publish_standalone(exchange, &agent, &base, &text, (activity, usage), dispatched_any),
    }
    emit_state(exchange.app, project_id, agent, AgentState::Idle, exchange.item_id)?;
    Ok(ParallelReply {
        text,
        activity: batch_activity,
        usage: batch_usage,
    })
}

// A réplica também conta um turno da tarefa: o limite do líder vale para ela.
fn register_replica_turn(
    exchange: &Exchange<'_>,
    agent: &Agent,
    base: &Agent,
    batch: Option<u64>,
) -> Result<bool, FlowError> {
    let turn_limit = batch.and_then(|id| {
        with_batch(exchange.state, id, |open| {
            open.counters.register_turn(base);
            policy::task_limit_reached(exchange.orchestration, &open.counters)
        })
        .flatten()
    });
    let Some(motive) = turn_limit else {
        return Ok(false);
    };
    open_decision(
        exchange.app,
        exchange.state,
        agent,
        exchange.key.project_id,
        exchange.item_id,
        exchange.request,
        limit_decision(motive),
    )?;
    Ok(true)
}

// Sem lote, a réplica fala direto na conversa; se ninguém mais foi acionado e o mapa acaba nela, o card chega ao fim.
fn publish_standalone(
    exchange: &Exchange<'_>,
    agent: &Agent,
    base: &Agent,
    text: &str,
    (activity, usage): (Option<TurnActivity>, Option<TurnUsage>),
    dispatched_any: bool,
) {
    let project_id = exchange.key.project_id;
    if !text.is_empty() {
        let _ = emit_message(
            exchange.app,
            project_id,
            Speaker::from(agent.clone()),
            Speaker::User,
            text,
            exchange.scope(),
            activity,
            None,
            usage,
        );
    }
    let Some(item_id) = exchange.item_id else {
        return;
    };
    if !dispatched_any
        && policy::reaches_flow_end(exchange.orchestration, base)
        && !validation::has_pending_card_work(exchange.app, project_id, item_id)
    {
        let _ = mark_flow_end(exchange.state, project_id, item_id, agent);
    }
}
