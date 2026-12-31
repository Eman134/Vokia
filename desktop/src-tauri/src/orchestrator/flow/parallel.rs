use std::time::Instant;

use tauri::{AppHandle, Manager};

use crate::agents::{Agent, Team};
use crate::claude::{ProjectAccess, TurnActivity, TurnUsage};
use crate::events::{AgentState, Speaker, VokiaEvent};
use crate::mcp::McpState;
use crate::orchestration::{instances, policy};
use crate::permissions::ExecutionOrigin;
use crate::providers::ToolTransport;
use crate::session_key::SessionKey;
use crate::state::AppState;
use crate::task::{Change, TaskOutcome};

use super::super::adapters::resolve_vokia_cli_path;
use super::super::advisor::{self, DelegationReviewInput, DelegationReviewOutcome};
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

pub(super) struct ParallelItemRequest<'a> {
    pub(super) key: SessionKey,
    pub(super) request: &'a str,
    pub(super) item_id: Option<&'a str>,
    pub(super) channel_id: Option<i64>,
    pub(super) run_id: Option<u64>,
    pub(super) batch: Option<u64>,
    pub(super) reply_to: Option<&'a Agent>,
    pub(super) feedback: bool,
}

// Delegação paralela: a instância responde ao pedido (com revisão do Advisor antes de devolver ao chamador).
pub(super) async fn run_parallel_item(
    app: &AppHandle,
    state: &AppState,
    req: ParallelItemRequest<'_>,
    team: &Team,
) -> Result<(TaskOutcome, ParallelReply), FlowError> {
    let ParallelItemRequest {
        key,
        request,
        item_id,
        channel_id,
        run_id,
        batch,
        reply_to,
        feedback,
    } = req;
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
        project_context(&project, None, crate::i18n::locale_from_app(app))
    } else {
        let tree = scan_structure(&project_dir).await;
        project_context(&project, tree.as_ref(), crate::i18n::locale_from_app(app))
    };
    let orchestration = load_orchestration(app)?;
    let working = working_dir(app, state, key.project_id, item_id, channel_id, orchestration.as_ref(), &project_dir, true, batch).await?;
    let (objective, variables) = batch_task(state, batch).unwrap_or_else(|| (request.to_string(), Vec::new()));
    let definition = parallel_definition(&key.agent, objective, variables);
    let origin = ExecutionOrigin { item_id: item_id.map(str::to_string), channel_id, ..ExecutionOrigin::project(key.project_id) };
    let mode = state.permissions.mode(app, &origin);
    let exchange = Exchange {
        app,
        state,
        project: ProjectAccess {
            dir: &working,
            attachments: &attachments_dir,
            extra_dirs: &[],
            mode,
            builtin_tools: true,
        },
        project_context: &context,
        request,
        original_request: request,
        user_request: None,
        item_id,
        channel_id,
        key: key.clone(),
        definition: &definition,
        team,
        orchestration: orchestration.as_ref(),
        run_id,
        reply_to,
        awaits_return: false,
    };
    let mut sessions = ExchangeSessions::per_step(&state.sessions, key.project_id);
    let result = answer_with_review(&exchange, &mut sessions, batch, feedback).await;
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
        Some(exchange.project.mode),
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
    prompt_text: &str,
) -> Result<StepReply, FlowError> {
    let project_id = exchange.key.project_id;
    let card = exchange.card_context();
    let locale = crate::i18n::locale_from_app(exchange.app);
    let (opening_note, follow_up_note) =
        plan_approval::mode_notes(exchange.app, &exchange.origin(), tool_mode, locale);
    let prompts = with_cache(exchange.state, project_id, |cache| {
        Ok(StepPrompts::build(
            cache,
            exchange.definition,
            agent,
            prompt_text,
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

struct ReplicaRound {
    text: String,
    activity: Option<TurnActivity>,
    usage: Option<TurnUsage>,
    batch_activity: Option<TurnActivity>,
    batch_usage: Option<TurnUsage>,
    raised_decision: bool,
    dispatched_any: bool,
}

fn requester_name_for(exchange: &Exchange<'_>, batch: Option<u64>) -> String {
    if let Some(requester) = exchange.reply_to {
        return exchange.team.name_of(&base_agent(requester)).to_string();
    }
    if let Some(id) = batch {
        if let Some(leader) = with_batch(exchange.state, id, |open| open.leader.clone()) {
            return exchange.team.name_of(&base_agent(&leader)).to_string();
        }
    }
    let locale = crate::i18n::locale_from_app(exchange.app);
    crate::i18n::text(locale, "orchestrator.advisor.callerTeam").to_string()
}

// Executa a réplica e, quando o Advisor encontra bugs ou melhorias, devolve para correção antes de retornar ao chamador.
async fn answer_with_review(
    exchange: &Exchange<'_>,
    sessions: &mut ExchangeSessions<'_>,
    batch: Option<u64>,
    feedback: bool,
) -> Result<ParallelReply, FlowError> {
    let agent = exchange.key.agent.clone();
    let base = base_agent(&agent);
    let project_id = exchange.key.project_id;
    let max_rounds = if feedback { 0 } else { advisor::max_review_rounds_for(exchange.app, project_id) };
    let requester_name = requester_name_for(exchange, batch);
    let agent_name = exchange.team.name_of(&base).to_string();
    let locale = crate::i18n::locale_from_app(exchange.app);
    let mut prompt = exchange.request.to_string();
    let mut previous_feedback: Option<String> = None;
    let mut round_index: u32 = 0;

    loop {
        if round_index > 0 {
            emit_state(exchange.app, project_id, agent.clone(), AgentState::Sending, exchange.item_id)?;
        }
        let round = execute_replica_round(exchange, sessions, &agent, &base, batch, &prompt).await?;
        let can_review = !feedback
            && !round.raised_decision
            && !round.dispatched_any
            && !round.text.trim().is_empty()
            && round_index < max_rounds;
        if can_review {
            let act_summary = advisor::summarize_activity(round.activity.as_ref());
            let review = advisor::review_delegation(
                exchange.app,
                &DelegationReviewInput {
                    project_id,
                    requester_name: &requester_name,
                    agent: &base,
                    agent_name: &agent_name,
                    item_id: exchange.item_id,
                    channel_id: exchange.channel_id,
                    request: exchange.request,
                    delivery: &round.text,
                    activity_summary: act_summary.as_deref(),
                    working_dir: Some(exchange.project.dir),
                    round: round_index + 1,
                    max_rounds,
                    previous_feedback: previous_feedback.as_deref(),
                },
            )
            .await;
            if let Some(DelegationReviewOutcome::NeedsFix { feedback: fb, .. }) = review {
                round_index += 1;
                prompt = advisor::build_revision_prompt(locale, &requester_name, &fb, round_index, max_rounds);
                previous_feedback = Some(fb);
                continue;
            }
        }
        match batch {
            Some(id) => announce_batch(exchange.app, exchange.state, id),
            None => publish_standalone(exchange, &agent, &base, &round.text, (round.activity, round.usage), round.dispatched_any),
        }
        emit_state(exchange.app, project_id, agent, AgentState::Idle, exchange.item_id)?;
        return Ok(ParallelReply {
            text: round.text,
            activity: round.batch_activity,
            usage: round.batch_usage,
        });
    }
}

// Um turno da réplica: as delegações dela entram no mesmo lote; o texto fica pronto para revisão do Advisor ou junção.
async fn execute_replica_round(
    exchange: &Exchange<'_>,
    sessions: &mut ExchangeSessions<'_>,
    agent: &Agent,
    base: &Agent,
    batch: Option<u64>,
    prompt_text: &str,
) -> Result<ReplicaRound, FlowError> {
    let project_id = exchange.key.project_id;
    let tool_mode = tool_mode_for(exchange, agent);
    let started = Instant::now();
    let StepReply {
        text: reply_text,
        outcome,
        activity: _,
        published: mut activity,
        mut usage,
    } = ask_replica(exchange, sessions, agent, tool_mode, prompt_text).await?;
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
            speaker: agent,
            item_id: exchange.item_id,
            team: exchange.team,
            user_request: exchange.user_request,
        },
        &reply_text,
    )?;
    record_turn_artifact_exchange(exchange, agent, started, prompt_text, &visible);
    if cards.changed {
        emit_backlog_changed(exchange.app, project_id)?;
    }
    // Decisões, propostas e confirmações da réplica entram no registro da tarefa, como no líder.
    let raised_decision = if let Some(decision) = outcome.decision.or(decision) {
        open_decision(exchange.app, exchange.state, agent, project_id, exchange.item_id, exchange.request, decision)?;
        true
    } else {
        false
    };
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
    let limited = register_replica_turn(exchange, agent, base, batch)?;
    let mut notes = rejected;
    // Mesma regra do líder: o que a réplica alterou (MCP ou texto) entra na tarefa e no que volta ao lote.
    let accepted: Vec<Change> = outcome.variables.accepted.into_iter().chain(applied.accepted).collect();
    let mut delegations = ReplicaDelegations {
        exchange,
        agent,
        base,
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
    Ok(ReplicaRound {
        text,
        activity,
        usage,
        batch_activity,
        batch_usage,
        raised_decision,
        dispatched_any,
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
