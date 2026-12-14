use std::collections::HashSet;

use tauri::{AppHandle, Manager};

use crate::agents::{replica_of, Agent, AgentRegistry, Team};
use crate::claude::{TurnActivity, TurnUsage};
use crate::db::{is_stage_finished, DbState, FlowEdge, OrchestrationSnapshot, FLOW_END, GATEWAY_PARALLEL, LINK_FLOW};
use crate::events::{AgentState, DecisionKind, Speaker, VokiaEvent};
use crate::i18n::locale_from_app;
use crate::mcp::SlotDecision;
use crate::orchestration::instances;
use crate::orchestration::policy::{
    HUMAN_GATE_END, HUMAN_GATE_NEVER, REVIEW_BATCH_TITLE, REVIEW_TASK_TITLE,
};
use crate::orchestration::snapshot::{flow_target, leader_of, node_id, placement_of};
use crate::orchestration::stages::STAGE_DONE;
use crate::orchestrator::turn_plan::TurnPlan;
use crate::session_key::SessionKey;
use crate::state::{AppState, Batch, DeferredSettlement, DeferredWake, FlowQueue, RequestContext};
use crate::task::Variable;

use super::super::economy;
use super::super::emit::{
    emit, emit_artifacts_changed, emit_backlog_changed, emit_feed_note, emit_message, emit_state,
    now_millis, reconcile_waiting, MessageScope,
};
use super::super::error::{FlowError, RequestOutcome};
use super::super::runs::is_agent_paused;
use super::super::turns::open_decision;
use super::super::validation;
use super::{
    dispatch_request, handle_request_from, load_orchestration, report_failure, set_stage_state,
    HUMAN_GATE_LOTE,
};

// Abre o lote de um turno do líder; o id devolvido vai nas trocas paralelas.
pub(in crate::orchestrator) fn open_batch(state: &AppState, batch: Batch) -> Result<u64, FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let id = flow.next_batch;
    flow.next_batch += 1;
    flow.batches.insert(id, batch);
    Ok(id)
}

pub(in crate::orchestrator) fn is_batch_open(state: &AppState, id: u64) -> bool {
    state
        .flow
        .lock()
        .is_ok_and(|flow| flow.batches.contains_key(&id))
}

// Objetivo e variáveis da tarefa do líder: a réplica usa o mesmo registro que o líder.
pub(in crate::orchestrator) fn batch_task(state: &AppState, batch: Option<u64>) -> Option<(String, Vec<Variable>)> {
    let id = batch?;
    let flow = state.flow.lock().ok()?;
    let open = flow.batches.get(&id)?;
    Some((open.objective.clone(), open.variables.clone()))
}

struct BatchItemResult {
    agent: Agent,
    name: String,
    text: String,
    activity: Option<TurnActivity>,
    usage: Option<TurnUsage>,
}

// Guarda o resultado de uma troca do lote; a última fecha o lote e vai para a junção.
#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) fn finish_item(
    app: &AppHandle,
    state: &AppState,
    team: &Team,
    batch: Option<u64>,
    agent: &Agent,
    text: String,
    activity: Option<TurnActivity>,
    usage: Option<TurnUsage>,
) {
    if let Some(id) = batch {
        settle_batch(
            app,
            state,
            id,
            Some(BatchItemResult {
                agent: agent.clone(),
                name: instances::display_name(team, agent),
                text,
                activity,
                usage,
            }),
        );
    }
}

// Fim do despacho do líder: solta a contagem própria do lote.
pub(in crate::orchestrator) fn seal_batch(app: &AppHandle, state: &AppState, batch: u64) {
    settle_batch(app, state, batch, None);
}

// Uma troca (ou o despacho) sai do lote; quando nada mais falta, a junção roda.
fn settle_batch(
    app: &AppHandle,
    state: &AppState,
    id: u64,
    result: Option<BatchItemResult>,
) {
    let from_seal = result.is_none();
    let (done, progress) = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        let Some(open) = flow.batches.get_mut(&id) else {
            return;
        };
        if let Some(item) = result {
            open.returned.push(item.agent);
            open.results.push((item.name, item.text));
            if let Some(activity) = item.activity {
                open.activities.push(activity);
            }
            if let Some(usage) = item.usage {
                open.usages.push(usage);
            }
        }
        open.pending = open.pending.saturating_sub(1);
        if open.pending == 0 {
            let closed = flow.batches.remove(&id);
            let progress = closed.as_ref().map(|batch| progress_event(batch, true));
            (closed, progress)
        } else {
            (None, Some(progress_event(open, false)))
        }
    };
    if let Some(progress) = progress {
        let _ = emit(app, progress);
    }
    if let Some(done) = done {
        let project_id = done.project_id;
        let item_id = done.item_id.clone();
        let join_failed = if let Err(error) = join_batch(app, state, done, from_seal) {
            let _ = report_failure(app, project_id, &error);
            Some(RequestOutcome::Failed)
        } else {
            None
        };
        match item_id.as_deref() {
            Some(item) => {
                flush_card_settlements_if_settled(app, state, project_id, item, join_failed);
            }
            None => {
                flush_batch_settlements(app, state, id, join_failed);
            }
        }
        reconcile_waiting(app, state, project_id);
    }
}

// Placar do lote: quantas trocas voltaram, quantas foram despachadas e quais ainda rodam.
fn progress_event(batch: &Batch, done: bool) -> VokiaEvent {
    let mut running = batch.started.clone();
    for returned in &batch.returned {
        if let Some(position) = running.iter().position(|agent| agent == returned) {
            running.remove(position);
        }
    }
    VokiaEvent::BatchProgress {
        project_id: batch.project_id,
        leader: batch.leader.clone(),
        item_id: batch.item_id.clone(),
        returned: batch.returned.len(),
        total: batch.dispatched.len(),
        running,
        dispatched: batch.dispatched.clone(),
        returned_agents: batch.returned.clone(),
        done,
    }
}

// Emite o placar do lote que ainda está aberto (usado depois do despacho do líder e da resposta de réplica).
pub(in crate::orchestrator) fn announce_batch(app: &AppHandle, state: &AppState, id: u64) {
    let progress = {
        let Ok(flow) = state.flow.lock() else {
            return;
        };
        flow.batches
            .get(&id)
            .map(|batch| progress_event(batch, false))
    };
    if let Some(progress) = progress {
        let _ = emit(app, progress);
    }
}

// Acesso ao lote aberto; None quando ele já fechou.
pub(in crate::orchestrator) fn with_batch<T>(state: &AppState, id: u64, action: impl FnOnce(&mut Batch) -> T) -> Option<T> {
    let mut flow = state.flow.lock().ok()?;
    flow.batches.get_mut(&id).map(action)
}

// Réplica usa o perfil do base: a política e os limites contam a delegação pelo agente base.
pub(in crate::orchestrator) fn base_agent(agent: &Agent) -> Agent {
    replica_of(agent.as_str())
        .and_then(|(base, _)| Agent::from_stored(base))
        .unwrap_or_else(|| agent.clone())
}

pub(in crate::orchestrator) fn merge_batch_usage(usages: &[TurnUsage]) -> Option<TurnUsage> {
    if usages.is_empty() {
        return None;
    }
    let add_u64 = |acc: &mut Option<u64>, val: Option<u64>| {
        if let Some(v) = val {
            *acc = Some(acc.unwrap_or(0).saturating_add(v));
        }
    };
    let max_u64 = |acc: &mut Option<u64>, val: Option<u64>| {
        if let Some(v) = val {
            *acc = Some(acc.map_or(v, |prev| prev.max(v)));
        }
    };
    let mut merged = TurnUsage::default();
    let mut saw_fallback_false = false;
    for usage in usages {
        if merged.provider.is_none() {
            merged.provider = usage
                .provider
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
        if merged.model.is_none() {
            merged.model = usage
                .model
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
        add_u64(&mut merged.input_tokens, usage.input_tokens);
        add_u64(&mut merged.output_tokens, usage.output_tokens);
        add_u64(&mut merged.cached_input_tokens, usage.cached_input_tokens);
        add_u64(&mut merged.cache_write_tokens, usage.cache_write_tokens);
        add_u64(&mut merged.thought_tokens, usage.thought_tokens);
        add_u64(&mut merged.duration_ms, usage.duration_ms);
        max_u64(&mut merged.context_tokens, usage.context_tokens);
        max_u64(&mut merged.context_window, usage.context_window);
        if let Some(cost) = usage.cost_usd.filter(|c| c.is_finite()) {
            merged.cost_usd = Some(merged.cost_usd.unwrap_or(0.0) + cost);
        }
        match usage.is_fallback {
            Some(true) => merged.is_fallback = Some(true),
            Some(false) => saw_fallback_false = true,
            None => {}
        }
    }
    if merged.is_fallback.is_none() && saw_fallback_false {
        merged.is_fallback = Some(false);
    }
    (merged != TurnUsage::default()).then_some(merged)
}

pub(in crate::orchestrator) fn merge_batch_activity(
    activities: &[TurnActivity],
) -> Option<TurnActivity> {
    if activities.is_empty() {
        return None;
    }
    let mut tools = Vec::new();
    let mut thinking_ms: Option<u64> = None;
    let mut thinking_parts: Vec<&str> = Vec::new();
    let mut current_step_label: Option<String> = None;
    let mut merged_plan: Option<TurnPlan> = None;

    for activity in activities {
        tools.extend(activity.tools.iter().cloned());
        if let Some(ms) = activity.thinking_ms {
            thinking_ms = Some(thinking_ms.unwrap_or(0).saturating_add(ms));
        }
        if let Some(text) = activity
            .thinking_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            thinking_parts.push(text);
        }
        if let Some(label) = activity
            .current_step_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            current_step_label = Some(label.to_string());
        }
        if let Some(plan) = activity.plan.as_ref().filter(|p| !p.is_empty()) {
            match &mut merged_plan {
                None => merged_plan = Some(plan.clone()),
                Some(existing) => {
                    if existing.explanation.is_none() {
                        existing.explanation = plan.explanation.clone();
                    }
                    existing.steps.extend(plan.steps.iter().cloned());
                }
            }
        }
    }

    let thinking_text = (!thinking_parts.is_empty()).then(|| thinking_parts.join("\n\n"));
    if tools.is_empty()
        && thinking_ms.is_none()
        && thinking_text.is_none()
        && current_step_label.is_none()
        && merged_plan.is_none()
    {
        return None;
    }
    Some(TurnActivity {
        thinking_ms,
        thinking_text,
        tools,
        current_step_label,
        plan: merged_plan,
    })
}

// Junção: uma entrada do líder com o resultado de cada troca, e o human_gate dispara com ela.
fn join_batch(
    app: &AppHandle,
    state: &AppState,
    batch: Batch,
    from_seal: bool,
) -> Result<(), FlowError> {
    let count = batch.results.len();
    let text = batch
        .results
        .iter()
        .map(|(name, text)| format!("{name}: {text}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let merged_activity = merge_batch_activity(&batch.activities);
    let merged_usage = merge_batch_usage(&batch.usages);
    emit_message(
        app,
        batch.project_id,
        Speaker::from(batch.leader.clone()),
        Speaker::User,
        &text,
        MessageScope {
            channel_id: batch.channel_id,
            item_id: batch.item_id.as_deref(),
        },
        merged_activity,
        None,
        merged_usage,
    )?;
    let snapshot = load_orchestration(app)?;
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(FlowError::Team)?;
    let join = snapshot
        .as_ref()
        .and_then(|snapshot| join_target(snapshot, &team, &batch));
    // A junção sai para o fim: os ramos paralelos não passam pelo laço de turnos (que marca o fim), então a junção
    // marca; a validação final abre em release_branch, quando o último ramo do card termina.
    if let (Some(JoinExit::End), Some(item)) = (&join, batch.item_id.as_deref()) {
        let last = batch.returned.last().unwrap_or(&batch.leader);
        mark_flow_end(state, batch.project_id, item, last)?;
        return emit_state(
            app,
            batch.project_id,
            batch.leader,
            AgentState::Idle,
            batch.item_id.as_deref(),
        );
    }
    if let Some(JoinExit::Agent(target)) = join {
        let max_instances = snapshot
            .as_ref()
            .and_then(|snapshot| placement_of(snapshot, &target))
            .map_or(1, |placement| state.economy.max_instances_of(placement.max_instances));
        let max_parallel = economy::max_parallel_of(state, snapshot.as_ref());
        let context = RequestContext::new(None, batch.item_id.clone(), batch.channel_id);
        count_branch(state, batch.project_id, batch.item_id.as_deref())?;
        dispatch_request(
            app,
            state,
            batch.project_id,
            &target,
            &crate::i18n::format(locale_from_app(app), "orchestrator.wake.branchResults", &[("results", &text)]),
            context,
            max_instances,
            max_parallel,
        )?;
        return emit_state(
            app,
            batch.project_id,
            batch.leader,
            AgentState::Idle,
            batch.item_id.as_deref(),
        );
    }
    let gate = snapshot.as_ref().map_or(HUMAN_GATE_LOTE, |snapshot| {
        snapshot.settings.human_gate.as_str()
    });
    let pending_stages = batch
        .item_id
        .as_deref()
        .is_some_and(|item| has_pending_plan_stages(app, batch.project_id, item));
    if gate == HUMAN_GATE_NEVER || (gate == HUMAN_GATE_END && pending_stages) {
        let wake_text = match batch.item_id.as_deref() {
            Some(item) => crate::i18n::format(locale_from_app(app), "orchestrator.wake.branchesReturnedCard", &[("item", item), ("results", &text)]),
            None => crate::i18n::format(locale_from_app(app), "orchestrator.wake.branchesReturned", &[("results", &text)]),
        };
        let from_agent = batch.returned.last().unwrap_or(&batch.leader);
        wake_leader_if_needed(
            app,
            state,
            batch.project_id,
            &batch.leader,
            from_agent,
            batch.item_id.as_deref(),
            batch.channel_id,
            wake_text,
            from_seal,
        );
        return emit_state(
            app,
            batch.project_id,
            batch.leader,
            AgentState::Idle,
            batch.item_id.as_deref(),
        );
    }
    let title = if gate == HUMAN_GATE_END {
        REVIEW_TASK_TITLE
    } else {
        REVIEW_BATCH_TITLE
    };
    open_decision(
        app,
        state,
        &batch.leader,
        batch.project_id,
        batch.item_id.as_deref(),
        &batch.objective,
        SlotDecision {
            kind: DecisionKind::Revisao,
            title: title.to_string(),
            detail: crate::i18n::format(locale_from_app(app), "orchestrator.wake.batchReviewDetail", &[("count", &count.to_string())]),
            options: Vec::new(),
            questions: Vec::new(),
        },
    )?;
    emit_state(
        app,
        batch.project_id,
        batch.leader,
        AgentState::Waiting,
        batch.item_id.as_deref(),
    )
}

enum JoinExit {
    Agent(Agent),
    End,
}

// Gateway paralelo de junção (2 ou mais entradas, uma saída) cujas entradas vêm todas dos ramos do lote: o destino da
// saída (um agente ou o fim do fluxo) recebe os resultados quando o último ramo volta.
fn join_target(snapshot: &OrchestrationSnapshot, team: &Team, batch: &Batch) -> Option<JoinExit> {
    let branches: HashSet<&str> = batch.dispatched.iter().map(node_id).collect();
    let flow_edges = |from: bool, gateway: &str| -> Vec<&FlowEdge> {
        snapshot
            .edges
            .iter()
            .filter(|edge| {
                edge.link == LINK_FLOW
                    && if from {
                        edge.from_node == gateway
                    } else {
                        edge.to_node == gateway
                    }
            })
            .collect()
    };
    snapshot
        .gateways
        .iter()
        .filter(|gateway| gateway.kind == GATEWAY_PARALLEL)
        .find_map(|gateway| {
            let entries = flow_edges(false, &gateway.id);
            let exits = flow_edges(true, &gateway.id);
            let from_branches = entries.len() >= 2
                && entries
                    .iter()
                    .all(|edge| branches.contains(edge.from_node.as_str()));
            match exits.as_slice() {
                [exit] if from_branches && exit.to_node == FLOW_END => Some(JoinExit::End),
                [exit] if from_branches => flow_target(team, &exit.to_node)
                    .cloned()
                    .map(JoinExit::Agent),
                _ => None,
            }
        })
}


// O card chegou ao fim do fluxo por este agente; a validação final espera o último ramo terminar.
pub(in crate::orchestrator) fn mark_flow_end(
    state: &AppState,
    project_id: i64,
    item_id: &str,
    speaker: &Agent,
) -> Result<(), FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    flow.ended
        .insert((project_id, item_id.to_string()), speaker.clone());
    Ok(())
}

// Cada troca com card é um ramo dele; a primeira registra o ramo principal.
pub(in crate::orchestrator) fn register_main_branch(
    state: &AppState,
    project_id: i64,
    item_id: Option<&str>,
) -> Result<(), FlowError> {
    let Some(item) = item_id else {
        return Ok(());
    };
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    flow.open_branches
        .entry((project_id, item.to_string()))
        .or_insert(1);
    Ok(())
}

// Um ramo novo do card: linha assíncrona, saída de gateway paralelo ou a entrega da junção.
pub(in crate::orchestrator) fn count_branch(
    state: &AppState,
    project_id: i64,
    item_id: Option<&str>,
) -> Result<(), FlowError> {
    let Some(item) = item_id else {
        return Ok(());
    };
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    *flow
        .open_branches
        .entry((project_id, item.to_string()))
        .or_insert(0) += 1;
    Ok(())
}

pub(in crate::orchestrator) struct BranchOutcome<'a> {
    pub(in crate::orchestrator) item_id: Option<&'a str>,
    pub(in crate::orchestrator) channel_id: Option<i64>,
    pub(in crate::orchestrator) stopped: Option<String>,
    pub(in crate::orchestrator) paused: bool,
    pub(in crate::orchestrator) parallel: bool,
    pub(in crate::orchestrator) batch: Option<u64>,
    pub(in crate::orchestrator) parallel_result: Option<String>,
    pub(in crate::orchestrator) reply_to: Option<&'a Agent>,
    pub(in crate::orchestrator) feedback: bool,
    pub(in crate::orchestrator) interrupted_by_user: bool,
}

// O ramo terminou (concluído ou não). Limpa a delegação ativa, fecha o ramo e acorda o líder quando necessário.
pub(in crate::orchestrator) async fn release_branch(
    app: &AppHandle,
    state: &AppState,
    team: &Team,
    key: &SessionKey,
    outcome: BranchOutcome<'_>,
) {
    if let Ok(mut flow) = state.flow.lock() {
        flow.active_delegations.remove(&(
            key.project_id,
            key.agent.clone(),
            outcome.item_id.map(str::to_string),
        ));
    }
    // Quem parou foi o usuário: ninguém é acordado para retomar ou redelegar o que ele mandou parar.
    let wakes = !outcome.interrupted_by_user;
    if outcome.feedback {
        if wakes {
            deliver_notice_feedback(app, team, key, &outcome);
        }
        return;
    }
    let Some(item) = outcome.item_id else {
        if wakes && outcome.parallel && outcome.batch.is_none() {
            if let Some(requester) = outcome
                .reply_to
                .filter(|agent| **agent != Agent::ember() && base_agent(agent) != base_agent(&key.agent))
            {
                let base = base_agent(&key.agent);
                let agent_name = team.name_of(&base);
                if let Some(reason) = outcome.stopped.as_deref().filter(|_| !outcome.paused) {
                    let wake_text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.delegationStopped", &[("agent", agent_name), ("reason", reason)]);
                    wake_leader_if_needed(
                        app,
                        state,
                        key.project_id,
                        requester,
                        &key.agent,
                        None,
                        outcome.channel_id,
                        wake_text,
                        false,
                    );
                } else if let Some(result) = outcome.parallel_result {
                    let wake_text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.delegationDone", &[("agent", agent_name), ("result", &result)]);
                    wake_leader_if_needed(
                        app,
                        state,
                        key.project_id,
                        requester,
                        &key.agent,
                        None,
                        outcome.channel_id,
                        wake_text,
                        false,
                    );
                }
            }
        }
        return;
    };
    let failed = outcome.stopped.is_some();
    let leader = resolve_card_leader(app, team, key.project_id, item, outcome.reply_to);
    let base = base_agent(&key.agent);
    let agent_name = team.name_of(&base);
    if !failed && !outcome.paused {
        sync_completed_branch_stage(app, key.project_id, item, &base, &leader, outcome.parallel);
    }
    if let Some(reason) = outcome.stopped.as_deref() {
        let text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.branchStoppedNote", &[("agent", agent_name), ("item", item), ("reason", reason)]);
        if let Ok(time) = now_millis() {
            let _ = emit_feed_note(app, key.project_id, Speaker::from(leader.clone()), &text, time);
        }
    }
    let branch_closed = close_branch(state, key.project_id, item, failed);
    if let Some((Some(speaker), finished)) = branch_closed {
        if let Err(error) =
            validation::on_flow_end(app, state, team, key.project_id, item, &speaker, finished)
                .await
        {
            let _ = report_failure(app, key.project_id, &error);
        }
        if !finished && outcome.batch.is_none() && !outcome.paused && wakes {
            if let Some(reason) = outcome.stopped.as_deref() {
                wake_for_branch_stop(
                    app,
                    state,
                    key,
                    &leader,
                    agent_name,
                    item,
                    outcome.channel_id,
                    reason,
                );
            }
        } else if finished
            && outcome.batch.is_none()
            && !outcome.paused
            && base_agent(&leader) != base
            && card_still_in_progress_with_pending_stages(app, key.project_id, item)
        {
            wake_for_branch_completion(app, state, key, &leader, agent_name, item, &outcome);
        }
        flush_card_settlements_if_settled(app, state, key.project_id, item, None);
        return;
    }
    if outcome.batch.is_some() {
        if branch_closed.is_some() {
            flush_card_settlements_if_settled(app, state, key.project_id, item, None);
        }
        return;
    }
    if let Some(reason) = outcome.stopped.as_deref() {
        if !outcome.paused && wakes {
            wake_for_branch_stop(
                app,
                state,
                key,
                &leader,
                agent_name,
                item,
                outcome.channel_id,
                reason,
            );
        }
        if branch_closed.is_some() {
            flush_card_settlements_if_settled(app, state, key.project_id, item, None);
        }
        return;
    }
    if branch_closed.is_some()
        && base_agent(&leader) != base
        && (outcome.parallel || has_pending_plan_stages(app, key.project_id, item))
    {
        wake_for_branch_completion(app, state, key, &leader, agent_name, item, &outcome);
    }
    if branch_closed.is_some() {
        flush_card_settlements_if_settled(app, state, key.project_id, item, None);
    }
}

fn wake_for_branch_completion(
    app: &AppHandle,
    state: &AppState,
    key: &SessionKey,
    leader: &Agent,
    agent_name: &str,
    item: &str,
    outcome: &BranchOutcome<'_>,
) {
    let locale = locale_from_app(app);
    let body = outcome
        .parallel_result
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| crate::i18n::text(locale, "orchestrator.wake.emptyResult"));
    let wake_text = crate::i18n::format(
        locale,
        "orchestrator.wake.delegationDoneCard",
        &[("agent", agent_name), ("item", item), ("result", body)],
    );
    wake_leader_if_needed(
        app,
        state,
        key.project_id,
        leader,
        &key.agent,
        Some(item),
        outcome.channel_id,
        wake_text,
        false,
    );
}

fn has_pending_plan_stages(app: &AppHandle, project_id: i64, item_id: &str) -> bool {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return false;
    };
    db.plan_stages(project_id, item_id)
        .map(|stages| {
            stages
                .iter()
                .any(|stage| !stage.column.as_deref().is_some_and(is_stage_finished))
        })
        .unwrap_or(false)
}

fn card_still_in_progress_with_pending_stages(app: &AppHandle, project_id: i64, item_id: &str) -> bool {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return false;
    };
    let in_progress = db
        .read_card(project_id, item_id)
        .is_ok_and(|card| card.column.as_deref() == Some("In progress"));
    in_progress && has_pending_plan_stages(app, project_id, item_id)
}

fn sync_completed_branch_stage(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    agent_base: &Agent,
    leader: &Agent,
    parallel: bool,
) {
    if item_id.starts_with("plano-") && item_id.contains('.') {
        let _ = set_stage_state(app, project_id, item_id, STAGE_DONE);
        let _ = emit_artifacts_changed(app, project_id);
        return;
    }
    if !parallel || *agent_base == base_agent(leader) {
        return;
    }
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    let Ok(stages) = db.plan_stages(project_id, item_id) else {
        return;
    };
    let pending_for_agent: Vec<_> = stages
        .iter()
        .filter(|stage| {
            stage.who == agent_base.as_str()
                && !stage.column.as_deref().is_some_and(is_stage_finished)
        })
        .collect();
    let target = if pending_for_agent.len() == 1 {
        pending_for_agent.first().copied()
    } else {
        let in_progress: Vec<_> = pending_for_agent
            .iter()
            .copied()
            .filter(|stage| stage.column.as_deref() == Some("In progress"))
            .collect();
        if in_progress.len() == 1 {
            in_progress.first().copied()
        } else {
            None
        }
    };
    if let Some(stage) = target {
        if db.set_task_stage_state(project_id, &stage.id, STAGE_DONE).is_ok() {
            let _ = emit_backlog_changed(app, project_id);
            let _ = emit_artifacts_changed(app, project_id);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn wake_for_branch_stop(
    app: &AppHandle,
    state: &AppState,
    key: &SessionKey,
    leader: &Agent,
    agent_name: &str,
    item_id: &str,
    channel_id: Option<i64>,
    reason: &str,
) {
    if base_agent(leader) == base_agent(&key.agent) {
        return;
    }
    let wake_text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.delegationStoppedCard", &[("agent", agent_name), ("item", item_id), ("reason", reason)]);
    wake_leader_if_needed(
        app,
        state,
        key.project_id,
        leader,
        &key.agent,
        Some(item_id),
        channel_id,
        wake_text,
        false,
    );
}

pub(in crate::orchestrator) fn wake_leader_for_interruption(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: &str,
    from_agent: &Agent,
    reason: &str,
) {
    let Ok(team) = app.state::<AgentRegistry>().team() else {
        return;
    };
    let leader = resolve_card_leader(app, &team, project_id, item_id, None);
    if base_agent(&leader) == base_agent(from_agent) {
        return;
    }
    let base = base_agent(from_agent);
    let agent_name = team.name_of(&base);
    let wake_text = crate::i18n::format(locale_from_app(app), "orchestrator.wake.delegationSilentCard", &[("agent", agent_name), ("item", item_id), ("reason", reason)]);
    wake_leader_if_needed(
        app,
        state,
        project_id,
        &leader,
        from_agent,
        Some(item_id),
        None,
        wake_text,
        false,
    );
}

pub(in crate::orchestrator) fn resolve_card_leader(
    app: &AppHandle,
    team: &Team,
    project_id: i64,
    item_id: &str,
    reply_to: Option<&Agent>,
) -> Agent {
    if let Some(requester) = reply_to
        .filter(|agent| **agent != Agent::ember() && team.profile(&base_agent(agent)).is_some())
    {
        return base_agent(requester);
    }
    if let Some(db) = app.state::<DbState>().db() {
        if let Ok(card) = db.read_card(project_id, item_id) {
            if let Some(owner) =
                Agent::from_stored(&card.who).filter(|agent| team.profile(agent).is_some())
            {
                return owner;
            }
        }
    }
    load_orchestration(app)
        .ok()
        .flatten()
        .map_or_else(|| leader_of(None), |snapshot| leader_of(Some(&snapshot)))
}

pub(in crate::orchestrator) fn has_open_decision_for(
    state: &AppState,
    project_id: i64,
    leader: &Agent,
    item_id: Option<&str>,
) -> bool {
    let Ok(decisions) = state.decisions.lock() else {
        return true;
    };
    let leader_base = base_agent(leader);
    decisions.values().any(|decision| {
        decision.project_id == project_id
            && (base_agent(&decision.agent) == leader_base
                || item_id.is_some_and(|item| decision.item_id.as_deref() == Some(item)))
    })
}

fn leader_is_busy_or_queued(
    state: &AppState,
    project_id: i64,
    leader: &Agent,
    allow_current_turn: bool,
) -> bool {
    let Ok(flow) = state.flow.lock() else {
        return true;
    };
    let leader_base = base_agent(leader);
    let has_queued = flow.pending.iter().any(|(key, queue)| {
        key.project_id == project_id
            && base_agent(&key.agent) == leader_base
            && !queue.is_empty()
    });
    if has_queued {
        return true;
    }
    if allow_current_turn {
        return false;
    }
    let is_active = |key: &SessionKey| {
        key.project_id == project_id
            && base_agent(&key.agent) == leader_base
            && flow.agent_states.get(&(project_id, key.agent.clone())) != Some(&AgentState::Waiting)
    };
    flow.pending.keys().any(is_active) || flow.running.keys().any(is_active)
}

#[allow(clippy::too_many_arguments)]
fn wake_leader_if_needed(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    leader: &Agent,
    from_agent: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
    text: String,
    allow_current_turn: bool,
) -> bool {
    let wake = DeferredWake {
        leader: leader.clone(),
        from_agent: from_agent.clone(),
        item_id: item_id.map(str::to_string),
        channel_id,
        text,
    };
    match wake_gate(app, state, project_id, leader, item_id) {
        WakeGate::Drop => false,
        WakeGate::Wake if !leader_is_busy_or_queued(state, project_id, leader, allow_current_turn) => {
            spawn_silent_requests(app, project_id, vec![wake]);
            true
        }
        WakeGate::Wake | WakeGate::Defer => {
            if let Ok(mut flow) = state.flow.lock() {
                flow.defer_wake(project_id, base_agent(leader), wake);
            }
            false
        }
    }
}

enum WakeGate {
    Wake,
    // Líder pausado ou com decisão aberta: o aviso espera, não some.
    Defer,
    // Card concluído ou apagado, ou projeto removido: não há mais a quem o aviso sirva.
    Drop,
}

fn wake_gate(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    leader: &Agent,
    item_id: Option<&str>,
) -> WakeGate {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return WakeGate::Drop;
    };
    if let Some(item) = item_id {
        match db.read_card(project_id, item) {
            Ok(card) if card.column.as_deref() == Some("Done") => return WakeGate::Drop,
            Err(_) => return WakeGate::Drop,
            Ok(_) => {}
        }
    } else if db
        .list_projects()
        .map_or(true, |projects| !projects.iter().any(|p| p.id == project_id))
    {
        return WakeGate::Drop;
    }
    if is_agent_paused(app, project_id, leader) || has_open_decision_for(state, project_id, leader, item_id) {
        return WakeGate::Defer;
    }
    WakeGate::Wake
}

// Entrega os avisos adiados ao líder que ficou livre (turno acabou, despausou ou a decisão foi respondida).
pub(in crate::orchestrator) fn flush_deferred_wake(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    agent: &Agent,
) {
    let leader_base = base_agent(agent);
    let wakes = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        flow.deferred_wakes
            .remove(&(project_id, leader_base.clone()))
            .unwrap_or_default()
    };
    let mut ready = Vec::new();
    let mut still_waiting = Vec::new();
    for wake in wakes {
        match wake_gate(app, state, project_id, &wake.leader, wake.item_id.as_deref()) {
            WakeGate::Wake => ready.push(wake),
            WakeGate::Defer => still_waiting.push(wake),
            WakeGate::Drop => {}
        }
    }
    if !still_waiting.is_empty() {
        if let Ok(mut flow) = state.flow.lock() {
            for wake in still_waiting {
                flow.defer_wake(project_id, leader_base.clone(), wake);
            }
        }
    }
    spawn_silent_requests(app, project_id, ready);
}

// Avisos do mesmo líder saem em ordem, numa só tarefa: o primeiro inicia o turno e os seguintes entram na fila.
fn spawn_silent_requests(app: &AppHandle, project_id: i64, wakes: Vec<DeferredWake>) {
    if wakes.is_empty() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for wake in wakes {
            deliver_silent_request(
                &app,
                project_id,
                wake.leader,
                Speaker::from(wake.from_agent),
                wake.item_id,
                wake.channel_id,
                wake.text,
            )
            .await;
        }
    });
}

// Pedido interno a um agente, sem gravar mensagem do usuário; agente ocupado recebe na fila.
async fn deliver_silent_request(
    app: &AppHandle,
    project_id: i64,
    recipient: Agent,
    from: Speaker,
    item_id: Option<String>,
    channel_id: Option<i64>,
    text: String,
) {
    let state = app.state::<AppState>();
    let mut context = RequestContext::new(None, item_id, channel_id);
    context.silent = true;
    if super::super::task_card::hold_if_paused(app, project_id, from.clone(), recipient.clone(), &text, &context) {
        return;
    }
    let _ = handle_request_from(app, &state, &text, from, recipient, project_id, context).await;
}

// Ao contrário do wake do líder, o retorno do aviso não é descartado com quem avisou ocupado: entra na fila dele.
fn deliver_notice_feedback(app: &AppHandle, team: &Team, key: &SessionKey, outcome: &BranchOutcome<'_>) {
    let Some(requester) = outcome.reply_to else {
        return;
    };
    let name = team.name_of(&base_agent(&key.agent)).to_string();
    let text = match (outcome.stopped.as_deref(), outcome.parallel_result.as_deref()) {
        (Some(reason), _) => crate::i18n::format(locale_from_app(app), "orchestrator.wake.noticeStopped", &[("agent", &name), ("reason", reason)]),
        (None, Some(result)) => crate::i18n::format(locale_from_app(app), "orchestrator.wake.noticeAnswered", &[("agent", &name), ("result", result)]),
        (None, None) => return,
    };
    spawn_silent_requests(
        app,
        key.project_id,
        vec![DeferredWake {
            leader: requester.clone(),
            from_agent: key.agent.clone(),
            item_id: None,
            channel_id: outcome.channel_id,
            text,
        }],
    );
}

// Fecha um ramo do card. Devolve None enquanto restam ramos abertos; no último, o agente que chegou ao fim (se algum
// chegou) e se todos os ramos terminaram sem parar por erro.
pub(in crate::orchestrator) fn close_branch(
    state: &AppState,
    project_id: i64,
    item: &str,
    failed: bool,
) -> Option<(Option<Agent>, bool)> {
    let mut flow = state.flow.lock().ok()?;
    let branch = (project_id, item.to_string());
    if failed {
        flow.stopped.insert(branch.clone());
    }
    let open = flow.open_branches.get(&branch).copied().unwrap_or(0);
    if open > 1 {
        flow.open_branches.insert(branch, open - 1);
        return None;
    }
    flow.open_branches.remove(&branch);
    let finished = !flow.stopped.remove(&branch);
    Some((flow.ended.remove(&branch), finished))
}

pub(in crate::orchestrator) fn worst_outcome(
    a: RequestOutcome,
    b: RequestOutcome,
) -> RequestOutcome {
    let rank = |outcome: RequestOutcome| match outcome {
        RequestOutcome::Failed => 2,
        RequestOutcome::Paused => 1,
        _ => 0,
    };
    if rank(b) > rank(a) {
        b
    } else {
        a
    }
}

pub(in crate::orchestrator) fn upsert_deferred(
    list: &mut Vec<DeferredSettlement>,
    entry: DeferredSettlement,
) {
    if let Some(existing) = list.iter_mut().find(|item| item.run_id == entry.run_id) {
        existing.outcome = worst_outcome(existing.outcome, entry.outcome);
    } else {
        list.push(entry);
    }
}

fn has_open_branch_for_card(flow: &FlowQueue, project_id: i64, item_id: &str) -> bool {
    flow.open_branches
        .get(&(project_id, item_id.to_string()))
        .copied()
        .unwrap_or(0)
        > 0
}

fn has_open_batch_for_card(flow: &FlowQueue, project_id: i64, item_id: &str) -> bool {
    flow.batches
        .values()
        .any(|batch| batch.project_id == project_id && batch.item_id.as_deref() == Some(item_id))
}

pub(in crate::orchestrator) fn emit_settlements(
    app: &AppHandle,
    settlements: Vec<DeferredSettlement>,
) -> Result<(), FlowError> {
    for settlement in settlements {
        emit(
            app,
            VokiaEvent::RequestSettled {
                run_id: settlement.run_id,
                project_id: settlement.project_id,
                outcome: settlement.outcome,
            },
        )?;
    }
    Ok(())
}

// Emite RequestSettled imediatamente apenas quando não há ramos nem lotes abertos para o card/lote;
// caso contrário, adia e acumula o pior desfecho até o último ramo/lote fechar.
#[allow(clippy::too_many_arguments)]
pub(in crate::orchestrator) fn settle_or_defer_runs(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    agent: &Agent,
    item_id: Option<&str>,
    batch: Option<u64>,
    run_ids: &[u64],
    outcome: RequestOutcome,
) -> Result<(), FlowError> {
    if run_ids.is_empty() {
        return Ok(());
    }
    let emit_now = {
        let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
        if let Some(item) = item_id {
            if has_open_branch_for_card(&flow, project_id, item)
                || has_open_batch_for_card(&flow, project_id, item)
            {
                let entries = flow
                    .deferred_card_settlements
                    .entry((project_id, item.to_string()))
                    .or_default();
                for &run_id in run_ids {
                    upsert_deferred(
                        entries,
                        DeferredSettlement {
                            run_id,
                            project_id,
                            outcome,
                        },
                    );
                }
                Vec::new()
            } else {
                run_ids
                    .iter()
                    .map(|&run_id| DeferredSettlement {
                        run_id,
                        project_id,
                        outcome,
                    })
                    .collect()
            }
        } else {
            let open_batch = batch
                .filter(|id| flow.batches.contains_key(id))
                .map(|id| (id, flow.batches.get(&id).and_then(|b| b.item_id.clone())))
                .or_else(|| {
                    flow.batches
                        .iter()
                        .find(|(_, b)| b.project_id == project_id && &b.leader == agent)
                        .map(|(id, b)| (*id, b.item_id.clone()))
                });
            match open_batch {
                Some((_, Some(card_item))) => {
                    let entries = flow
                        .deferred_card_settlements
                        .entry((project_id, card_item))
                        .or_default();
                    for &run_id in run_ids {
                        upsert_deferred(
                            entries,
                            DeferredSettlement {
                                run_id,
                                project_id,
                                outcome,
                            },
                        );
                    }
                    Vec::new()
                }
                Some((batch_id, None)) => {
                    let entries = flow
                        .deferred_batch_settlements
                        .entry(batch_id)
                        .or_default();
                    for &run_id in run_ids {
                        upsert_deferred(
                            entries,
                            DeferredSettlement {
                                run_id,
                                project_id,
                                outcome,
                            },
                        );
                    }
                    Vec::new()
                }
                None => run_ids
                    .iter()
                    .map(|&run_id| DeferredSettlement {
                        run_id,
                        project_id,
                        outcome,
                    })
                    .collect(),
            }
        }
    };
    emit_settlements(app, emit_now)
}

pub(in crate::orchestrator) fn mark_deferred_failed(
    state: &AppState,
    project_id: i64,
    item_id: Option<&str>,
    batch_id: Option<u64>,
) {
    let Ok(mut flow) = state.flow.lock() else {
        return;
    };
    if let Some(item) = item_id {
        if let Some(entries) = flow
            .deferred_card_settlements
            .get_mut(&(project_id, item.to_string()))
        {
            for entry in entries.iter_mut() {
                entry.outcome = worst_outcome(entry.outcome, RequestOutcome::Failed);
            }
        }
    }
    if let Some(id) = batch_id {
        if let Some(entries) = flow.deferred_batch_settlements.get_mut(&id) {
            for entry in entries.iter_mut() {
                entry.outcome = worst_outcome(entry.outcome, RequestOutcome::Failed);
            }
        }
    }
}

pub(in crate::orchestrator) fn flush_card_settlements_if_settled(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: &str,
    min_outcome: Option<RequestOutcome>,
) {
    let pending = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        if has_open_branch_for_card(&flow, project_id, item_id)
            || has_open_batch_for_card(&flow, project_id, item_id)
        {
            return;
        }
        flow.deferred_card_settlements
            .remove(&(project_id, item_id.to_string()))
            .unwrap_or_default()
    };
    let pending = apply_min_outcome(pending, min_outcome);
    let _ = emit_settlements(app, pending);
}

pub(in crate::orchestrator) fn flush_batch_settlements(
    app: &AppHandle,
    state: &AppState,
    batch_id: u64,
    min_outcome: Option<RequestOutcome>,
) {
    let pending = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        flow.deferred_batch_settlements
            .remove(&batch_id)
            .unwrap_or_default()
    };
    let pending = apply_min_outcome(pending, min_outcome);
    let _ = emit_settlements(app, pending);
}

pub(in crate::orchestrator) fn flush_orphaned_batch_settlements(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    min_outcome: Option<RequestOutcome>,
) {
    let pending = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        let orphaned: Vec<u64> = flow
            .deferred_batch_settlements
            .iter()
            .filter(|(batch_id, list)| {
                !flow.batches.contains_key(batch_id)
                    && list.iter().any(|entry| entry.project_id == project_id)
            })
            .map(|(batch_id, _)| *batch_id)
            .collect();
        let mut collected = Vec::new();
        for batch_id in orphaned {
            if let Some(entries) = flow.deferred_batch_settlements.remove(&batch_id) {
                for entry in entries {
                    upsert_deferred(&mut collected, entry);
                }
            }
        }
        collected
    };
    let pending = apply_min_outcome(pending, min_outcome);
    let _ = emit_settlements(app, pending);
}

fn apply_min_outcome(
    mut settlements: Vec<DeferredSettlement>,
    min_outcome: Option<RequestOutcome>,
) -> Vec<DeferredSettlement> {
    if let Some(min) = min_outcome {
        for entry in &mut settlements {
            entry.outcome = worst_outcome(entry.outcome, min);
        }
    }
    settlements
}

