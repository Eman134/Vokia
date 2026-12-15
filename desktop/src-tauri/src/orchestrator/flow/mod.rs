use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::agents::replica_of;
use crate::attachments;
use crate::agents::{Agent, AgentError, AgentProfile, AgentRegistry, Team};
use crate::claude::{LimitName, ProjectAccess, TurnActivity, TurnUsage, UsageLimit};
use crate::db::{BacklogItem, Db, DbError, DbState, OrchestrationSnapshot};
use crate::i18n::{locale_from_app, Locale};
use crate::events::{AgentState, DecisionKind, Speaker, VokiaEvent};
use crate::mcp::McpState;
use crate::orchestration::counters::TaskCounters;
use crate::orchestration::instances;
use crate::orchestration::policy::{self, placed_participants, Passage, Verdict};
use crate::orchestration::worktree_policy::{
    leader_limit, plan_has_parallel_stages, policy_for_card, should_use, WorktreeContext,
};
use crate::projects::worktree;
use crate::roles::RoleRegistry;
use crate::session_key::SessionKey;
use crate::state::{
    ActiveDelegation, AppState, DeferredSettlement, FlowQueue, HeldRequest, PendingDecision, QueuedJob,
    RequestContext,
    WaitingDelegation, WaitingReason, DEFAULT_DELEGATION_PING_SECS, MAX_DELEGATION_PING_SECS,
    MIN_DELEGATION_PING_SECS,
};
use crate::task::{
    fast_definition, long_request_text, needs_llm_interpreter, parse_definition, ActiveTask, TaskDefinition,
    TaskOutcome, CONVERSATION_VAR,
};

use super::agent_session::ask_step;
use super::archive::archive_task;
use super::emit::{
    emit, emit_backlog_changed, emit_feed_note, emit_message, emit_state, now_millis,
    reconcile_waiting, report_limits, MessageScope,
};
use super::error::{FlowError, RequestOutcome};
use super::{advisor, checkpoint, decision_store, economy, task_card};
use super::command_consent;
use super::{plan_approval, questionnaire};
use super::firecrawl_consent;
use super::project_context::{
    load_project, project_context, project_context_without_tree, project_dir, project_dir_of, project_id_from_choice,
    scan_structure,
};
use super::prompts::{channel_note, general_channel_note, interpreter_role, no_names, StepPrompts};
use super::runs::{
    auto_pause_on_limit, begin_run, end_run, interrupt_paused_run, is_agent_paused, pause_run,
    RESUME_NOTE,
};
use super::session_pool::ExchangeSessions;
use super::text_fallback::{read_reply, TextContext};
use super::turns::{
    briefed_text_delegation, count_passage, edge_passages, first_speaker, open_decision, record_passage, run_turns,
    with_cache, Exchange, USER_LABEL,
};
use super::validation::{self, VALIDATION_RETURN};

mod batch;
mod persist;
mod rules;
mod watchdog;

pub(in crate::orchestrator) use batch::*;
use rules::{answers_without_motive, limit_decision, parallel_definition};
pub(crate) use watchdog::{emit_stage, publish_plan_stage_change, publish_stage, schedule_done_cleanup, set_stage_state, spawn_dead_worktree_sweeper, spawn_delegation_watchdog};
pub(in crate::orchestrator) use watchdog::spawn_stage_request;
#[cfg(test)]
use watchdog::{stage_is_moving, sweep_silent_delegations};
use crate::orchestration::snapshot::placement_of;
use crate::task::Change;

// Sem configuração de gate, a junção segue o padrão do projeto: revisão a cada lote.
pub(crate) use persist::{restore_pending, save_pending};

const HUMAN_GATE_LOTE: &str = "lote";
const READY_COLUMN: &str = "Ready";
// Cabeçalho do pedido "Executar" de um card, montado em src/features/backlog/runPrompt.ts (RUN_TITLE_PREFIX):
// é ele que aprova o plano proposto e tira o card do Backlog. Mudar um lado exige mudar o outro.
const RUN_ITEM_PREFIX: &str = "Execute o item ";
const QUEUED_COMBINED_TEXT: &str = "orchestrator.queue.combined";
const QUEUED_SECTION_HEADER: &str = "orchestrator.queue.section";
const EMBER_MAX_INSTANCES: i64 = 3;
const WORKTREE_WITHOUT_COMMITS: &str =
    "O repositório ainda não tem commits; o card roda na pasta do projeto, sem worktree.";

fn pick_ember_instance(state: &AppState, project_id: i64) -> Agent {
    let Ok(flow) = state.flow.lock() else {
        return Agent::ember();
    };
    instances::pick(&Agent::ember(), EMBER_MAX_INSTANCES, |candidate| {
        flow.pending.contains_key(&SessionKey {
            project_id,
            agent: candidate.clone(),
        })
    })
    .unwrap_or_else(Agent::ember)
}

fn pick_team_instance(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    recipient: &Agent,
    item_id: Option<&str>,
) -> Agent {
    if replica_of(recipient.as_str()).is_some() {
        return recipient.clone();
    }
    let max_instances = load_orchestration(app)
        .ok()
        .flatten()
        .and_then(|snapshot| placement_of(&snapshot, recipient).map(|p| state.economy.max_instances_of(p.max_instances)))
        .unwrap_or(1);
    if max_instances <= 1 {
        return recipient.clone();
    }
    let Ok(flow) = state.flow.lock() else {
        return recipient.clone();
    };
    let key_of = |candidate: &Agent| SessionKey {
        project_id,
        agent: candidate.clone(),
    };
    instances::pick_for_item(
        recipient,
        max_instances,
        |candidate| item_id.is_some_and(|item| flow.running.get(&key_of(candidate)).is_some_and(|running| running == item)),
        |candidate| {
            let key = key_of(candidate);
            flow.pending.contains_key(&key) || flow.running.contains_key(&key)
        },
        |candidate| {
            item_id.is_some_and(|item| {
                state
                    .turn_plans
                    .get(candidate, Some(project_id), Some(item))
                    .is_some()
            })
        },
    )
    .unwrap_or_else(|| recipient.clone())
}

fn request_instance(app: &AppHandle, state: &AppState, project_id: i64, recipient: &Agent, item_id: Option<&str>) -> Agent {
    if *recipient == Agent::ember() {
        pick_ember_instance(state, project_id)
    } else {
        pick_team_instance(app, state, project_id, recipient, item_id)
    }
}

// Mesma escolha de instância que o pedido faria agora; ocupada quer dizer que ele entraria na fila dela.
pub fn request_target(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    recipient: &Agent,
    item_id: Option<&str>,
) -> Result<(Agent, bool), FlowError> {
    let agent = request_instance(app, state, project_id, recipient, item_id);
    let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let busy = flow.pending.contains_key(&SessionKey {
        project_id,
        agent: agent.clone(),
    });
    Ok((agent, busy))
}

fn hold_request(
    state: &AppState,
    project_id: i64,
    from: Speaker,
    recipient: Agent,
    request: &str,
    context: RequestContext,
) -> Result<(), FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    flow.held_requests.push(HeldRequest {
        project_id,
        from,
        recipient,
        text: request.to_string(),
        context,
    });
    Ok(())
}

// A trava saiu (despausa, decisão respondida ou dispensada): o que ficou segurado volta em ordem, e o que ainda
// estiver travado é segurado de novo por handle_request_from.
pub(crate) fn release_held(app: &AppHandle, state: &AppState, project_id: i64) {
    let held: Vec<HeldRequest> = {
        let Ok(mut flow) = state.flow.lock() else {
            return;
        };
        let (held, kept) = std::mem::take(&mut flow.held_requests)
            .into_iter()
            .partition(|request| request.project_id == project_id);
        flow.held_requests = kept;
        held
    };
    if !held.is_empty() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            for request in held {
                let _ = handle_request_from(
                    &app,
                    &state,
                    &request.text,
                    request.from,
                    request.recipient,
                    request.project_id,
                    request.context,
                )
                .await;
            }
        });
    }
    let leaders: Vec<Agent> = state
        .flow
        .lock()
        .map(|flow| {
            flow.deferred_wakes
                .keys()
                .filter(|(pid, _)| *pid == project_id)
                .map(|(_, agent)| agent.clone())
                .collect()
        })
        .unwrap_or_default();
    for leader in &leaders {
        batch::flush_deferred_wake(app, state, project_id, leader);
    }
    drain_waiting(app, state, project_id);
}

pub async fn handle_request(
    app: &AppHandle,
    state: &AppState,
    request: &str,
    recipient: Agent,
    project_id: i64,
    context: RequestContext,
) -> Result<RequestOutcome, FlowError> {
    handle_request_from(
        app,
        state,
        request,
        Speaker::User,
        recipient,
        project_id,
        context,
    )
    .await
}

// O pedido pode vir de quem não é o usuário (o líder devolvendo uma task reprovada pela validação automática).
pub(crate) async fn handle_request_from(
    app: &AppHandle,
    state: &AppState,
    request: &str,
    from: Speaker,
    recipient: Agent,
    project_id: i64,
    context: RequestContext,
) -> Result<RequestOutcome, FlowError> {
    if let Some(problem) = app.state::<DbState>().problem() {
        return Err(FlowError::DatabaseUnavailable(problem.reason));
    }
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(FlowError::Team)?;
    project_dir(app, project_id)?;
    // Decisão pendente no card impede prosseguimento automático até ser respondida ou o usuário mandar seguir.
    if from != Speaker::User {
        if let Some(item_id) = context.item_id.as_deref() {
            let blocked = state.decisions.lock().is_ok_and(|decisions| {
                decisions
                    .values()
                    .any(|d| d.project_id == project_id && d.item_id.as_deref() == Some(item_id))
            });
            if blocked {
                hold_request(state, project_id, from, recipient, request, context)?;
                return Ok(RequestOutcome::Queued);
            }
        }
    }
    // Nova mensagem do usuário cancela imediatamente qualquer continuação automática em curso.
    if from == Speaker::User && !context.silent {
        state.continuations.cancel_agent(project_id, &recipient);
    }
    // Retomada não repete o pedido no feed: o pedido original já está gravado; só avisa quem continua.
    if context.silent {
        // Ping interno silencioso: envia o pedido ao agente sem poluir o histórico do chat.
    } else if context.resumed_run.is_some() {
        emit_message(
            app,
            project_id,
            Speaker::from(recipient.clone()),
            Speaker::User,
            RESUME_NOTE,
            MessageScope {
                channel_id: None,
                item_id: context.item_id.as_deref(),
            },
            None,
            None,
            None,
        )?;
    } else {
        emit_message(
            app,
            project_id,
            from.clone(),
            Speaker::from(recipient.clone()),
            request,
            MessageScope {
                channel_id: context.channel_id,
                item_id: context.item_id.as_deref(),
            },
            None,
            None,
            None,
        )?;
        // Só depois da mensagem gravada: antes disso o anexo ainda é rascunho e pode ser descartado.
        if !context.attachments.is_empty() {
            app.state::<DbState>()
                .require()?
                .mark_attachments_sent(project_id, &context.attachments)?;
        }
    }
    let enriched_request = if from == Speaker::User && !context.silent {
        crate::commands::tweet::enrich_request_with_tweets(request).await
    } else {
        None
    };
    let request_for_agent = enriched_request.as_deref().unwrap_or(request);
    let resolved_agent = if context.resumed_run.is_none() {
        request_instance(app, state, project_id, &recipient, context.item_id.as_deref())
    } else {
        recipient
    };
    let key = SessionKey {
        project_id,
        agent: resolved_agent,
    };
    if is_agent_paused(app, project_id, &key.agent) {
        // O usuário vê o "pausado" e decide; o pedido de outro agente não pode sumir: espera a despausa.
        if from != Speaker::User {
            let mut held = context;
            // A mensagem já foi para o feed; ao voltar ela não se repete.
            held.silent = true;
            hold_request(state, project_id, from, key.agent, request, held)?;
            return Ok(RequestOutcome::Queued);
        }
        return Ok(RequestOutcome::Paused);
    }
    if context.steer {
        if let Ok(true) = state.sessions.steer_active_turn(&key, request_for_agent).await {
            return Ok(RequestOutcome::Steered);
        }
    }
    if !start_or_enqueue(app, state, key.clone(), request_for_agent, context.clone())? {
        return Ok(RequestOutcome::Queued);
    }
    // Fire-and-ack: pedidos da UI com run_id disparam em background e liberam o chamador imediatamente.
    if context.run_id.is_some() && context.resumed_run.is_none() {
        spawn_flow(app, key, request_for_agent.to_string(), context);
        return Ok(RequestOutcome::Started);
    }
    let item_id = context.item_id.clone();
    let result = run_flow(
        app,
        state,
        key.clone(),
        request_for_agent,
        context,
        &team,
    )
    .await;
    if result.is_err() {
        abandon_flow(app, state, &key, item_id.as_deref());
    }
    result
}

pub async fn answer_decision(
    app: &AppHandle,
    state: &AppState,
    id: u64,
    answer: &str,
) -> Result<(), FlowError> {
    let (decision, round_text) = {
        let mut decisions = state
            .decisions
            .lock()
            .map_err(|_| FlowError::DecisionsPoisoned)?;
        // Devolver sem motivo é recusado com a decisão ainda aberta: só some depois de aceita.
        let pending = decisions.get(&id).ok_or(FlowError::UnknownDecision)?;
        let motive_prefix = if pending.kind == DecisionKind::Validacao {
            Some(VALIDATION_RETURN)
        } else if pending.kind == DecisionKind::Plano {
            Some(plan_approval::PLAN_ADJUST)
        } else if checkpoint::is_checkpoint(&pending.request) {
            Some(checkpoint::CHECKPOINT_ADJUST)
        } else {
            None
        };
        if motive_prefix.is_some_and(|prefix| answers_without_motive(answer, prefix)) {
            return Err(DbError::ReturnMotiveRequired.into());
        }
        let round_text = (!pending.questions.is_empty())
            .then(|| questionnaire::answers_text(locale_from_app(app), &pending.title, &pending.questions, answer))
            .transpose()?;
        (decisions.remove(&id).ok_or(FlowError::UnknownDecision)?, round_text)
    };
    let project_id = decision.project_id;
    let result = apply_decision_answer(app, state, id, decision, answer, round_text).await;
    release_held(app, state, project_id);
    result
}

async fn apply_decision_answer(
    app: &AppHandle,
    state: &AppState,
    id: u64,
    decision: PendingDecision,
    answer: &str,
    round_text: Option<String>,
) -> Result<(), FlowError> {
    decision_store::resolve(app, id, Some(answer))?;
    crate::shell::sync_user_attention(app, false);
    if let Some(item_id) = decision.item_id.as_deref() {
        task_card::schedule_publish(app, decision.project_id, item_id);
    }
    if checkpoint::is_checkpoint(&decision.request) {
        let result = checkpoint::apply_answer(app, &decision, answer);
        reconcile_waiting(app, state, decision.project_id);
        return result;
    }
    if decision.kind == DecisionKind::Validacao {
        let result = answer_validation(app, state, &decision, answer).await;
        reconcile_waiting(app, state, decision.project_id);
        return result;
    }
    if advisor::is_advisor_decision(&decision.request) {
        advisor::apply_answer(app, decision.project_id, &decision.request, answer)?;
        reconcile_waiting(app, state, decision.project_id);
        return Ok(());
    }
    if economy::is_economy_decision(&decision.request) {
        economy::apply_answer(app, answer)?;
        reconcile_waiting(app, state, decision.project_id);
        return Ok(());
    }
    if decision.kind == DecisionKind::Plano {
        record_orch_event(
            app,
            decision.project_id,
            decision.item_id.as_deref(),
            Some(decision.agent.as_str()),
            "decision_answered",
            serde_json::json!({ "decisionId": id, "kind": "plan_approval", "answer": answer }),
        );
        let text = plan_approval::apply_answer(app, decision.project_id, answer)?;
        return resume_agent(app, state, decision, &text).await;
    }
    if decision.kind == DecisionKind::FastPath {
        record_orch_event(
            app,
            decision.project_id,
            decision.item_id.as_deref(),
            Some(decision.agent.as_str()),
            "decision_answered",
            serde_json::json!({ "decisionId": id, "kind": "fast_path", "answer": answer }),
        );
        let lower = answer.to_lowercase();
        if lower.contains("promover") || lower.contains("card") {
            let db_state = app.state::<DbState>();
            let db = db_state.require()?;
            let promoted_id = match decision.item_id.as_deref() {
                Some(existing) if !existing.starts_with("quick-") => existing.to_string(),
                maybe_quick => {
                    let title = if decision.title.trim().is_empty() {
                        "Fast Path promovido".to_string()
                    } else {
                        decision.title.clone()
                    };
                    let description = if !decision.detail.trim().is_empty() {
                        Some(decision.detail.clone())
                    } else if !decision.request.trim().is_empty() {
                        Some(decision.request.clone())
                    } else {
                        None
                    };
                    let created = db
                        .create_card(
                            decision.project_id,
                            &crate::db::NewCard {
                                title,
                                description,
                                origin: "fast_path".to_string(),
                                links: Vec::new(),
                            },
                        )
                        .map_err(FlowError::from)?;
                    if let Some(quick_id) = maybe_quick {
                        if let Ok(Some(qr)) = db.get_quick_run(decision.project_id, quick_id) {
                            if let (Some(wt), Some(br)) = (qr.worktree_path, qr.branch) {
                                let _ = db.set_item_worktree(
                                    decision.project_id,
                                    &created.id,
                                    Some(&wt),
                                    Some(&br),
                                );
                            }
                            let _ = db.mark_quick_run_promoted(decision.project_id, quick_id, &created.id);
                        }
                    }
                    let _ = emit_backlog_changed(app, decision.project_id);
                    created.id
                }
            };
            let text = format!(
                "Decisão Fast Path: o usuário optou por **Promover para card** (card #{promoted_id}). Siga pelo fluxo normal de card e planejamento."
            );
            return resume_agent(app, state, decision, &text).await;
        }
        let text = format!(
            "Decisão Fast Path: o usuário optou por **Seguir como Fast Path** ({answer}). Execute diretamente de forma enxuta sem criar card ou breakdown formal."
        );
        return resume_agent(app, state, decision, &text).await;
    }
    if let Some(text) = round_text {
        record_orch_event(
            app,
            decision.project_id,
            decision.item_id.as_deref(),
            Some(decision.agent.as_str()),
            "decision_answered",
            serde_json::json!({ "decisionId": id, "kind": "questionnaire", "answer": answer }),
        );
        return resume_agent(app, state, decision, &text).await;
    }
    if command_consent::is_pending(state, id)? {
        let answered = command_consent::apply_answer(app, state, id, answer).await?;
        record_orch_event(
            app,
            decision.project_id,
            decision.item_id.as_deref(),
            Some(decision.agent.as_str()),
            "decision_answered",
            serde_json::json!({ "decisionId": id, "kind": "command_confirmation", "answer": answer }),
        );
        return match answered {
            Some(answered) => resume_after_confirmation(app, state, decision, &answered).await,
            None => {
                reconcile_waiting(app, state, decision.project_id);
                Ok(())
            }
        };
    }
    record_orch_event(
        app,
        decision.project_id,
        decision.item_id.as_deref(),
        Some(decision.agent.as_str()),
        "decision_answered",
        serde_json::json!({ "decisionId": id, "title": decision.title, "answer": answer }),
    );
    if decision.kind == DecisionKind::Consentimento {
        firecrawl_consent::apply_answer(app, answer)?;
    }
    let text = format!(
        "Decisão \"{}\" (sobre o pedido: {}): {answer}",
        decision.title, decision.request
    );
    let (project_id, item_id, channel_id) = match chosen_project(app, &decision, answer) {
        Ok(Some(chosen)) if chosen != decision.project_id => (chosen, None, None),
        Ok(_) => (decision.project_id, decision.item_id, decision.channel_id),
        Err(error) => {
            reconcile_waiting(app, state, decision.project_id);
            return Err(error);
        }
    };
    if project_id != decision.project_id {
        reconcile_waiting(app, state, decision.project_id);
    }
    let context = RequestContext::new(None, item_id, channel_id);
    let result = handle_request(app, state, &text, decision.agent, project_id, context).await;
    if !matches!(result, Ok(RequestOutcome::Finished)) {
        reconcile_waiting(app, state, project_id);
    }
    result.map(|_| ())
}

async fn resume_after_confirmation(
    app: &AppHandle,
    state: &AppState,
    decision: PendingDecision,
    answered: &command_consent::AnsweredConfirmation,
) -> Result<(), FlowError> {
    let text = command_consent::resume_text(locale_from_app(app), answered);
    resume_agent(app, state, decision, &text).await
}

// A resposta volta ao agente que perguntou, sem aparecer no chat como mensagem do usuário.
// O comando confirmado pode ter apagado o próprio projeto (delete_project, erase_all_data): aí não há turno a retomar.
async fn resume_agent(
    app: &AppHandle,
    state: &AppState,
    decision: PendingDecision,
    text: &str,
) -> Result<(), FlowError> {
    let project_gone = matches!(
        app.state::<DbState>().require()?.project(decision.project_id),
        Err(DbError::ProjectNotFound(_))
    );
    if project_gone {
        reconcile_waiting(app, state, decision.project_id);
        return Ok(());
    }
    let mut context = RequestContext::new(None, decision.item_id, decision.channel_id);
    context.silent = true;
    let result = handle_request(app, state, text, decision.agent, decision.project_id, context).await;
    if !matches!(result, Ok(RequestOutcome::Finished)) {
        reconcile_waiting(app, state, decision.project_id);
    }
    result.map(|_| ())
}

pub fn dismiss_decision(app: &AppHandle, state: &AppState, id: u64) -> Result<(), FlowError> {
    let decision = {
        let mut decisions = state
            .decisions
            .lock()
            .map_err(|_| FlowError::DecisionsPoisoned)?;
        decisions.remove(&id).ok_or(FlowError::UnknownDecision)?
    };
    command_consent::discard(state, id);
    decision_store::resolve(app, id, None)?;
    crate::shell::sync_user_attention(app, false);
    record_orch_event(
        app,
        decision.project_id,
        decision.item_id.as_deref(),
        Some(decision.agent.as_str()),
        "decision_dismissed",
        serde_json::json!({ "decisionId": id, "title": decision.title }),
    );
    if let Some(item_id) = decision.item_id.as_deref() {
        task_card::schedule_publish(app, decision.project_id, item_id);
    }
    reconcile_waiting(app, state, decision.project_id);
    release_held(app, state, decision.project_id);
    Ok(())
}

fn record_orch_event(
    app: &AppHandle,
    project_id: i64,
    item_id: Option<&str>,
    agent: Option<&str>,
    kind: &str,
    payload: serde_json::Value,
) {
    if let Some(db_state) = app.try_state::<DbState>() {
        if let Some(db) = db_state.db() {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let _ = db.append_orch_event(project_id, item_id, agent, kind, &payload, now_ms);
        }
    }
}

// Validação final: "Concluir" fecha o card sem falar com agente; "Devolver: <motivo>" volta a task ao líder.
async fn answer_validation(
    app: &AppHandle,
    state: &AppState,
    decision: &PendingDecision,
    answer: &str,
) -> Result<(), FlowError> {
    let item_id = decision
        .item_id
        .as_deref()
        .ok_or(FlowError::UnknownDecision)?;
    match answer.strip_prefix(VALIDATION_RETURN) {
        Some(rest) => {
            let motive = rest.trim_start_matches(':');
            validation::return_task(app, state, decision.project_id, item_id, motive).await
        }
        None => validation::conclude_card(app, decision.project_id, item_id),
    }
}

// Escolha de projeto feita pelo Ember, pelo id do rótulo. O card de origem pertence ao projeto original e não vai junto.
fn chosen_project(
    app: &AppHandle,
    decision: &PendingDecision,
    answer: &str,
) -> Result<Option<i64>, FlowError> {
    let asks_project = decision.agent == Agent::ember()
        && decision.kind != DecisionKind::Consentimento
        && decision.options.iter().any(|option| option == answer);
    if !asks_project {
        return Ok(None);
    }
    project_id_from_choice(app, answer)
}

// Delegação paralela: uma instância ociosa do base; todas ocupadas, fila da instância base; no teto de max_parallel, espera no projeto (nada se perde).
#[allow(clippy::too_many_arguments)]
pub(super) fn dispatch_request(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    base: &Agent,
    request: &str,
    context: RequestContext,
    max_instances: i64,
    max_parallel: i64,
) -> Result<(), FlowError> {
    let parallel = RequestContext {
        parallel: true,
        ..context
    };
    // Conta a troca no lote antes de qualquer caminho (inicia, fila ou espera), para a junção não sair cedo.
    if let Some(batch) = parallel.batch {
        let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
        if let Some(open) = flow.batches.get_mut(&batch) {
            open.pending += 1;
            open.dispatched.push(base.clone());
        }
    }
    start_dispatch(
        app,
        state,
        project_id,
        base,
        request,
        parallel,
        max_instances,
        max_parallel,
        true,
    )
}

// Delegação do orquestrador: o líder roda a cadeia inteira no próprio fluxo (é ele quem espera os ajudantes),
// enquanto quem delegou fica livre. Mesmas regras de instância, teto e espera de `dispatch_request`.
#[allow(clippy::too_many_arguments)]
pub(super) fn dispatch_flow(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    base: &Agent,
    request: &str,
    context: RequestContext,
    max_instances: i64,
    max_parallel: i64,
) -> Result<(), FlowError> {
    start_dispatch(
        app,
        state,
        project_id,
        base,
        request,
        context,
        max_instances,
        max_parallel,
        true,
    )
}

struct ResolvedWorktree {
    target_item_id: String,
    target_card: Option<BacklogItem>,
    // Etapa sem escolha própria herda a do card raiz.
    workspace_mode: Option<String>,
    context: WorktreeContext,
}

fn resolve_root_card(
    db: &Db,
    project_id: i64,
    item_id: &str,
) -> Result<Option<(BacklogItem, BacklogItem)>, FlowError> {
    let card = match db.read_card(project_id, item_id) {
        Ok(card) => card,
        Err(DbError::BacklogItemNotFound(_) | DbError::ProjectNotFound(_)) => return Ok(None),
        Err(error) => return Err(FlowError::Orchestration(error)),
    };
    let mut root = card.clone();
    let mut seen = HashSet::new();
    seen.insert(root.id.clone());
    while let Some(parent_id) = root.parent.as_deref() {
        if !seen.insert(parent_id.to_string()) {
            break;
        }
        match db.read_card(project_id, parent_id) {
            Ok(parent) => root = parent,
            Err(DbError::BacklogItemNotFound(_) | DbError::ProjectNotFound(_)) => break,
            Err(error) => return Err(FlowError::Orchestration(error)),
        }
    }
    Ok(Some((card, root)))
}

fn resolve_root_id(db: &Db, project_id: i64, item_id: &str) -> Result<String, FlowError> {
    Ok(resolve_root_card(db, project_id, item_id)?
        .map(|(_, root)| root.id)
        .unwrap_or_else(|| item_id.to_string()))
}

fn project_has_other_active_root(
    db: Option<&Db>,
    flow: &FlowQueue,
    project_id: i64,
    current_root_id: &str,
) -> Result<bool, FlowError> {
    let mut active_items: Vec<&str> = Vec::new();
    for (key, active_item) in &flow.running {
        if key.project_id == project_id && !active_item.trim().is_empty() {
            active_items.push(active_item.as_str());
        }
    }
    for ((pid, active_item), count) in &flow.open_branches {
        if *pid == project_id && *count > 0 && !active_item.trim().is_empty() {
            active_items.push(active_item.as_str());
        }
    }
    for ((pid, _, _), delegation) in &flow.active_delegations {
        if *pid == project_id {
            if let Some(active_item) = delegation.item_id.as_deref() {
                if !active_item.trim().is_empty() {
                    active_items.push(active_item);
                }
            }
        }
    }
    for active_item in active_items {
        let other_root = match db {
            Some(db) => resolve_root_id(db, project_id, active_item)?,
            None => active_item.to_string(),
        };
        if other_root != current_root_id {
            return Ok(true);
        }
    }
    Ok(false)
}

fn resolve_worktree_context(
    db: Option<&Db>,
    flow: &FlowQueue,
    project_id: i64,
    item_id: &str,
    worktrees_root: &Path,
    is_parallel: bool,
    batch_id: Option<u64>,
) -> Result<ResolvedWorktree, FlowError> {
    let batch_parallel = batch_id
        .and_then(|id| flow.batches.get(&id))
        .is_some_and(|batch| batch.dispatched.len() > 1 || batch.pending > 1);
    let cards = match db {
        Some(db) => resolve_root_card(db, project_id, item_id)?,
        None => None,
    };
    let Some((card, root)) = cards else {
        let open_branches_parallel = flow
            .open_branches
            .get(&(project_id, item_id.to_string()))
            .copied()
            .unwrap_or(0)
            > 1;
        return Ok(ResolvedWorktree {
            target_item_id: item_id.to_string(),
            target_card: None,
            workspace_mode: None,
            context: WorktreeContext {
                has_existing_worktree: worktree::worktree_path_for(worktrees_root, item_id)
                    .is_dir(),
                project_in_use: project_has_other_active_root(db, flow, project_id, item_id)?,
                parallel_intent: is_parallel || batch_parallel || open_branches_parallel,
            },
        });
    };
    let deps = match db {
        Some(db) => db
            .plan_dependencies(project_id, &root.id)
            .map_err(FlowError::Orchestration)?,
        None => Vec::new(),
    };
    let plan_parallel = plan_has_parallel_stages(&deps);
    let open_branches_parallel = flow
        .open_branches
        .get(&(project_id, root.id.clone()))
        .copied()
        .unwrap_or(0)
        > 1
        || flow
            .open_branches
            .get(&(project_id, card.id.clone()))
            .copied()
            .unwrap_or(0)
            > 1;
    // Etapa sequencial de plano reutiliza o card raiz para não duplicar worktree nem alternar pasta.
    let target_card = if card.parent.is_some() && !plan_parallel && !is_parallel {
        root.clone()
    } else {
        card.clone()
    };
    let target_item_id = target_card.id.clone();
    let has_existing_worktree = target_card
        .worktree_path
        .as_deref()
        .is_some_and(|path| !path.trim().is_empty())
        || worktree::worktree_path_for(worktrees_root, &target_item_id).is_dir();
    let project_in_use = project_has_other_active_root(db, flow, project_id, &root.id)?;
    let parallel_intent =
        is_parallel || batch_parallel || open_branches_parallel || plan_parallel;
    let workspace_mode = target_card
        .workspace_mode
        .clone()
        .or_else(|| root.workspace_mode.clone());
    Ok(ResolvedWorktree {
        target_item_id,
        target_card: Some(target_card),
        workspace_mode,
        context: WorktreeContext {
            has_existing_worktree,
            project_in_use,
            parallel_intent,
        },
    })
}

// Card que ainda não tem worktree e cujo líder já usa o máximo dele: o pedido espera.
struct WorktreeWait {
    leader: String,
    item_id: String,
    max: i64,
}

// O modo Econômico pode trocar a política de worktree do mapa enquanto estiver ativo.
fn policy_of(app: &AppHandle, snapshot: &OrchestrationSnapshot) -> String {
    app.state::<AppState>()
        .economy
        .worktree_policy(&snapshot.settings.worktree_policy)
}

fn worktree_wait(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    context: &RequestContext,
) -> Result<Option<WorktreeWait>, FlowError> {
    let Some(item_id) = context.item_id.as_deref() else {
        return Ok(None);
    };
    let Some(snapshot) = load_orchestration(app)? else {
        return Ok(None);
    };
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return Ok(None);
    };
    let root = worktree::project_worktrees_dir(
        &app.path().app_data_dir().map_err(FlowError::ArchivePath)?,
        project_id,
    );
    let resolved = {
        let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
        resolve_worktree_context(
            Some(db),
            &flow,
            project_id,
            item_id,
            &root,
            context.parallel,
            context.batch,
        )?
    };
    let Some(target_card) = resolved.target_card else {
        return Ok(None);
    };
    let policy = policy_of(app, &snapshot);
    if !should_use(
        policy_for_card(resolved.workspace_mode.as_deref(), &policy),
        &resolved.context,
        Some(&resolved.target_item_id),
    ) {
        return Ok(None);
    }
    let project = load_project(app, project_id)?;
    if !Path::new(&project.path).ancestors().any(|p| p.join(".git").exists()) {
        return Ok(None);
    }
    if target_card.worktree_path.is_some() {
        return Ok(None);
    }
    let Some(max) = leader_limit(&snapshot, &target_card.who) else {
        return Ok(None);
    };
    let in_use = db
        .count_team_worktrees(&target_card.who)
        .map_err(FlowError::Orchestration)?;
    Ok((in_use >= max).then(|| WorktreeWait {
        leader: target_card.who,
        item_id: resolved.target_item_id,
        max,
    }))
}

// Segue o despacho já contado no lote; `announce` avisa o líder só na primeira espera por worktree.
#[allow(clippy::too_many_arguments)]
fn start_dispatch(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    base: &Agent,
    request: &str,
    parallel: RequestContext,
    max_instances: i64,
    max_parallel: i64,
    announce: bool,
) -> Result<(), FlowError> {
    let key_of = |agent: &Agent| SessionKey {
        project_id,
        agent: agent.clone(),
    };
    let paused_reason = if is_agent_paused(app, project_id, base) {
        Some(WaitingReason::Paused)
    } else if task_card::is_item_paused(app, project_id, parallel.item_id.as_deref()) {
        Some(WaitingReason::TaskPaused)
    } else {
        None
    };
    if let Some(reason) = paused_reason {
        let item_id = parallel.item_id.clone();
        let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
        flow.waiting
            .entry(project_id)
            .or_default()
            .push_back(WaitingDelegation {
                base: base.clone(),
                text: request.to_string(),
                context: parallel,
                reason,
                queued_at: Instant::now(),
            });
        drop(flow);
        if let Some(item_id) = item_id.as_deref() {
            task_card::schedule_publish(app, project_id, item_id);
        }
        return Ok(());
    }
    if let Some(wait) = worktree_wait(app, state, project_id, &parallel)? {
        if announce {
            if let Some(leader) = Agent::from_stored(&wait.leader) {
                let text = crate::i18n::format(
                    locale_from_app(app),
                    "orchestrator.worktreeWait",
                    &[("item", &wait.item_id), ("max", &wait.max.to_string())],
                );
                emit_feed_note(app, project_id, Speaker::from(leader), &text, now_millis()?)?;
            }
        }
        let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
        flow.waiting
            .entry(project_id)
            .or_default()
            .push_back(WaitingDelegation {
                base: base.clone(),
                text: request.to_string(),
                context: parallel,
                reason: WaitingReason::WorktreeLimit,
                queued_at: Instant::now(),
            });
        return Ok(());
    }
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let Some(agent) = instances::pick_with_affinity(
        base,
        max_instances,
        |agent| {
            let k = key_of(agent);
            flow.pending.contains_key(&k) || flow.running.contains_key(&k)
        },
        |agent| {
            parallel
                .item_id
                .as_deref()
                .is_some_and(|item| state.turn_plans.get(agent, Some(project_id), Some(item)).is_some())
        },
    ) else {
        let key = key_of(base);
        let pending = flow.pending.entry(key.clone()).or_default();
        push_pending_job(app, pending, &key, request.to_string(), parallel);
        return Ok(());
    };
    let running = active_running_count(&flow, project_id);
    if running >= max_parallel {
        flow.waiting
            .entry(project_id)
            .or_default()
            .push_back(WaitingDelegation {
                base: base.clone(),
                text: request.to_string(),
                context: parallel,
                reason: WaitingReason::MaxParallel,
                queued_at: Instant::now(),
            });
        return Ok(());
    }
    let key = key_of(&agent);
    flow.pending.insert(key.clone(), VecDeque::new());
    flow.active_delegations.insert(
        (project_id, agent.clone(), parallel.item_id.clone()),
        new_delegation(project_id, &agent, &parallel),
    );
    drop(flow);
    spawn_flow(app, key, request.to_string(), parallel);
    Ok(())
}

// Aviso roda o agente e devolve a resposta a quem avisou. Vai sem card: o ramo de card exige abertura contada
// pela cadeia do líder, e um aviso não deve encerrar nem validar o fluxo do card.
#[allow(clippy::too_many_arguments)]
pub(super) fn dispatch_notice(
    app: &AppHandle,
    state: &AppState,
    snapshot: Option<&OrchestrationSnapshot>,
    project_id: i64,
    from: &Agent,
    to: &Agent,
    request: &str,
    run_id: Option<u64>,
    channel_id: Option<i64>,
) -> Result<(), FlowError> {
    let max_instances = snapshot
        .and_then(|snapshot| placement_of(snapshot, to))
        .map_or(1, |placement| state.economy.max_instances_of(placement.max_instances));
    let mut context = RequestContext::new(run_id, None, channel_id);
    context.reply_to = Some(from.clone());
    context.feedback = true;
    dispatch_request(
        app,
        state,
        project_id,
        to,
        request,
        context,
        max_instances,
        economy::max_parallel_of(state, snapshot),
    )
}

fn new_delegation(project_id: i64, to_agent: &Agent, context: &RequestContext) -> ActiveDelegation {
    ActiveDelegation {
        project_id,
        to_agent: to_agent.clone(),
        item_id: context.item_id.clone(),
        created_at: Instant::now(),
        ping_interval: Duration::from_secs(
            context
                .ping_seconds
                .unwrap_or(DEFAULT_DELEGATION_PING_SECS)
                .clamp(MIN_DELEGATION_PING_SECS, MAX_DELEGATION_PING_SECS),
        ),
        activated: false,
        retries: 0,
        batch: context.batch,
    }
}

fn spawn_flow(app: &AppHandle, key: SessionKey, request: String, context: RequestContext) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let project_id = key.project_id;
        let state = app.state::<AppState>();
        let item_id = context.item_id.clone();
        let batch_id = context.batch;
        let run_id = context.run_id;
        let team = match app.state::<AgentRegistry>().team() {
            Ok(team) => team,
            Err(error) => {
                let _ = report_failure(&app, project_id, &FlowError::Team(error));
                abandon_pre_flow(&app, &state, &key, item_id.as_deref(), batch_id, run_id);
                return;
            }
        };
        if let Err(error) = run_flow(&app, &state, key.clone(), &request, context, &team).await {
            let _ = report_failure(&app, project_id, &error);
            abandon_flow(&app, &state, &key, item_id.as_deref());
        }
    });
}

fn abandon_pre_flow(
    app: &AppHandle,
    state: &AppState,
    key: &SessionKey,
    item_id: Option<&str>,
    batch_id: Option<u64>,
    run_id: Option<u64>,
) {
    if let Some(id) = run_id {
        let _ = settle_or_defer_runs(
            app,
            state,
            key.project_id,
            &key.agent,
            item_id,
            batch_id,
            &[id],
            RequestOutcome::Failed,
        );
    }
    if let Some(batch) = batch_id {
        mark_deferred_failed(state, key.project_id, item_id, Some(batch));
        seal_batch(app, state, batch);
    }
    abandon_flow(app, state, key, item_id);
}

// O fluxo não chegou a rodar: solta a reserva da sessão e o ramo do card, para não prender open_branches nem pending.
fn abandon_flow(app: &AppHandle, state: &AppState, key: &SessionKey, item_id: Option<&str>) {
    let mut queued_settlements = Vec::new();
    if let Ok(mut flow) = state.flow.lock() {
        if let Some(deque) = flow.pending.remove(key) {
            for job in deque {
                if let Some(run_id) = job.context.run_id {
                    upsert_deferred(
                        &mut queued_settlements,
                        DeferredSettlement {
                            run_id,
                            project_id: key.project_id,
                            outcome: RequestOutcome::Failed,
                        },
                    );
                }
            }
        }
        flow.running.remove(key);
        flow.active_delegations
            .remove(&(key.project_id, key.agent.clone(), item_id.map(str::to_string)));
    }
    if let Some(db) = app.state::<DbState>().db() {
        let _ = db.clear_flow_queue_for_session(key.project_id, &key.agent);
    }
    if let Some(item) = item_id {
        close_branch(state, key.project_id, item, true);
        flush_card_settlements_if_settled(
            app,
            state,
            key.project_id,
            item,
            Some(RequestOutcome::Failed),
        );
    } else {
        flush_orphaned_batch_settlements(
            app,
            state,
            key.project_id,
            Some(RequestOutcome::Failed),
        );
    }
    let _ = emit_settlements(app, queued_settlements);
    reconcile_waiting(app, state, key.project_id);
    drain_waiting(app, state, key.project_id);
}

/// Interrompe qualquer execução, fila ou delegação ativa de um card e o devolve para Ready se estava em andamento.
pub(crate) async fn stop_task_flow(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: &str,
) -> Result<bool, FlowError> {
    let mut active_keys = Vec::new();
    let mut removed_db_ids = Vec::new();
    let mut stopped_settlements = Vec::new();
    let mut had_pending = false;

    if let Ok(mut flow) = state.flow.lock() {
        active_keys = flow
            .running
            .iter()
            .filter(|(key, running)| key.project_id == project_id && running.as_str() == item_id)
            .map(|(key, _)| key.clone())
            .collect();

        for (key, deque) in flow.pending.iter_mut() {
            if key.project_id != project_id {
                continue;
            }
            let before = deque.len();
            deque.retain(|job| {
                let matches = job.context.item_id.as_deref() == Some(item_id);
                if matches {
                    if let Some(id) = job.db_id {
                        removed_db_ids.push(id);
                    }
                    if let Some(run_id) = job.context.run_id {
                        upsert_deferred(
                            &mut stopped_settlements,
                            DeferredSettlement {
                                run_id,
                                project_id,
                                outcome: RequestOutcome::Failed,
                            },
                        );
                    }
                }
                !matches
            });
            if deque.len() != before {
                had_pending = true;
            }
        }

        if let Some(waiting) = flow.waiting.get_mut(&project_id) {
            let before = waiting.len();
            waiting.retain(|entry| {
                let matches = entry.context.item_id.as_deref() == Some(item_id);
                if matches {
                    if let Some(run_id) = entry.context.run_id {
                        upsert_deferred(
                            &mut stopped_settlements,
                            DeferredSettlement {
                                run_id,
                                project_id,
                                outcome: RequestOutcome::Failed,
                            },
                        );
                    }
                }
                !matches
            });
            if waiting.len() != before {
                had_pending = true;
            }
        }

        let before_delegations = flow.active_delegations.len();
        flow.active_delegations
            .retain(|(p, _, item), _| !(*p == project_id && item.as_deref() == Some(item_id)));
        if flow.active_delegations.len() != before_delegations {
            had_pending = true;
        }

        let card_batches: Vec<u64> = flow
            .batches
            .iter()
            .filter(|(_, b)| b.project_id == project_id && b.item_id.as_deref() == Some(item_id))
            .map(|(id, _)| *id)
            .collect();
        for batch_id in card_batches {
            flow.batches.remove(&batch_id);
            had_pending = true;
            if let Some(entries) = flow.deferred_batch_settlements.remove(&batch_id) {
                for mut entry in entries {
                    entry.outcome = worst_outcome(entry.outcome, RequestOutcome::Failed);
                    upsert_deferred(&mut stopped_settlements, entry);
                }
            }
        }

        // O que esperava para acordar ou retomar o card parado não volta mais.
        flow.take_deferred_wakes(|pid, wake| pid == project_id && wake.item_id.as_deref() == Some(item_id));
        flow.held_requests.retain(|request| {
            !(request.project_id == project_id && request.context.item_id.as_deref() == Some(item_id))
        });

        let card_key = (project_id, item_id.to_string());
        flow.open_branches.remove(&card_key);
        flow.ended.remove(&card_key);
        flow.stopped.remove(&card_key);
        if let Some(entries) = flow.deferred_card_settlements.remove(&card_key) {
            for mut entry in entries {
                entry.outcome = worst_outcome(entry.outcome, RequestOutcome::Failed);
                upsert_deferred(&mut stopped_settlements, entry);
            }
        }
    }

    let _ = emit_settlements(app, stopped_settlements);

    if let Some(db) = app.state::<DbState>().db() {
        for id in removed_db_ids {
            let _ = db.remove_flow_job(id);
        }
    }

    for key in &active_keys {
        state.continuations.cancel_agent(project_id, &key.agent);
        let _ = state.sessions.interrupt_turn(key).await;
    }

    if let Ok(mut decisions) = state.decisions.lock() {
        decisions.retain(|_, d| !(d.project_id == project_id && d.item_id.as_deref() == Some(item_id)));
    }
    let _ = decision_store::dismiss_item(app, project_id, item_id);
    crate::shell::sync_user_attention(app, false);
    task_card::forget_paused(app, state, project_id, item_id);

    if let Some(db) = app.state::<DbState>().db() {
        if let Ok(card) = db.read_card(project_id, item_id) {
            // advance_card só leva para In progress/In review: a volta para Ready é o movimento do quadro.
            if card.column.as_deref() == Some("In progress")
                && db.move_backlog_item(project_id, item_id, READY_COLUMN).is_ok()
            {
                let _ = db.add_card_activity(
                    project_id,
                    item_id,
                    crate::i18n::text(locale_from_app(app), "orchestrator.cardStoppedActivity"),
                );
                let _ = emit_backlog_changed(app, project_id);
            }
        }
    }

    reconcile_waiting(app, state, project_id);
    drain_waiting(app, state, project_id);

    Ok(!active_keys.is_empty() || had_pending)
}

/// Interrompe imediatamente o turno atual de um agente (sem pausá-lo globalmente),
/// encerra também quem estava esperando por ele (em cadeia) e registra "Parado" na conversa.
pub(crate) async fn stop_agent_turn(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    agent: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> Result<bool, FlowError> {
    let waiters = collect_and_clear_waiters(app, state, project_id, agent, item_id);

    let mut any_interrupted =
        stop_single_agent_turn(app, state, project_id, agent, item_id, channel_id).await?;
    for (waiter, waiter_item) in waiters {
        let stopped = stop_single_agent_turn(
            app,
            state,
            project_id,
            &waiter,
            waiter_item.as_deref().or(item_id),
            channel_id,
        )
        .await?;
        any_interrupted = any_interrupted || stopped;
    }

    reconcile_waiting(app, state, project_id);
    drain_waiting(app, state, project_id);
    Ok(any_interrupted)
}

async fn stop_single_agent_turn(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    agent: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> Result<bool, FlowError> {
    state.continuations.cancel_agent(project_id, agent);
    let key = SessionKey {
        project_id,
        agent: agent.clone(),
    };
    let interrupted = state.sessions.interrupt_turn(&key).await.unwrap_or(false);
    let (active_item, active_channel) = if let Ok(mut flow) = state.flow.lock() {
        let item = flow.running.remove(&key);
        let chan = flow.agent_channels.get(&(project_id, agent.clone())).copied();
        (item, chan)
    } else {
        (None, None)
    };
    let effective_item = item_id.map(str::to_string).or(active_item);
    let effective_channel = if effective_item.is_some() {
        None
    } else {
        channel_id.or(active_channel)
    };
    let _ = emit_state(
        app,
        project_id,
        agent.clone(),
        AgentState::Idle,
        effective_item.as_deref(),
    );
    let _ = crate::orchestrator::emit::emit_feed_note_scoped(
        app,
        project_id,
        Speaker::from(agent.clone()),
        crate::i18n::text(locale_from_app(app), "orchestrator.stoppedNote"),
        now_millis()?,
        effective_channel,
        effective_item.as_deref(),
    );
    Ok(interrupted)
}

fn collect_and_clear_waiters(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    root_agent: &Agent,
    item_id: Option<&str>,
) -> Vec<(Agent, Option<String>)> {
    let mut visited = HashSet::new();
    visited.insert(root_agent.clone());
    let mut queue = VecDeque::new();
    queue.push_back(root_agent.clone());
    let mut result = Vec::new();
    let mut stopped_settlements = Vec::new();
    let mut removed_db_ids = Vec::new();

    if let Ok(mut flow) = state.flow.lock() {
        while let Some(current) = queue.pop_front() {
            let key = SessionKey {
                project_id,
                agent: current.clone(),
            };
            if let Some(turn_waiters) = flow.turn_waiters.remove(&key) {
                for waiter in turn_waiters {
                    if visited.insert(waiter.clone()) {
                        let waiter_item = flow
                            .running
                            .get(&SessionKey {
                                project_id,
                                agent: waiter.clone(),
                            })
                            .cloned();
                        queue.push_back(waiter.clone());
                        result.push((waiter, waiter_item));
                    }
                }
            }

            let mut matched_batch_ids = HashSet::new();
            let current_base = batch::base_agent(&current);

            if let Some(pending) = flow.pending.get_mut(&key) {
                let mut kept = VecDeque::with_capacity(pending.len());
                while let Some(job) = pending.pop_front() {
                    let is_waiter_job = (job.context.reply_to.is_some() || job.context.batch.is_some())
                        && item_id.is_none_or(|id| job.context.item_id.as_deref() == Some(id));
                    if is_waiter_job {
                        if let Some(batch_id) = job.context.batch {
                            matched_batch_ids.insert(batch_id);
                        }
                        if let Some(requester) = job.context.reply_to.clone() {
                            if visited.insert(requester.clone()) {
                                queue.push_back(requester.clone());
                                result.push((requester, job.context.item_id.clone()));
                            }
                        }
                        if let Some(run_id) = job.context.run_id {
                            upsert_deferred(
                                &mut stopped_settlements,
                                DeferredSettlement {
                                    run_id,
                                    project_id,
                                    outcome: RequestOutcome::Failed,
                                },
                            );
                        }
                        if let Some(db_id) = job.db_id {
                            removed_db_ids.push(db_id);
                        }
                    } else {
                        kept.push_back(job);
                    }
                }
                *pending = kept;
            }

            if let Some(waiting) = flow.waiting.get_mut(&project_id) {
                let mut kept = VecDeque::with_capacity(waiting.len());
                while let Some(entry) = waiting.pop_front() {
                    let matches = entry.base == current_base
                        && item_id.is_none_or(|id| entry.context.item_id.as_deref() == Some(id));
                    if matches {
                        if let Some(batch_id) = entry.context.batch {
                            matched_batch_ids.insert(batch_id);
                        }
                        if let Some(requester) = entry.context.reply_to.clone() {
                            if visited.insert(requester.clone()) {
                                queue.push_back(requester.clone());
                                result.push((requester, entry.context.item_id.clone()));
                            }
                        }
                        if let Some(run_id) = entry.context.run_id {
                            upsert_deferred(
                                &mut stopped_settlements,
                                DeferredSettlement {
                                    run_id,
                                    project_id,
                                    outcome: RequestOutcome::Failed,
                                },
                            );
                        }
                    } else {
                        kept.push_back(entry);
                    }
                }
                *waiting = kept;
            }

            flow.active_delegations.retain(|(pid, to_agent, del_item), delegation| {
                let matches = *pid == project_id
                    && to_agent == &current
                    && item_id.is_none_or(|id| del_item.as_deref() == Some(id));
                if matches {
                    if let Some(batch_id) = delegation.batch {
                        matched_batch_ids.insert(batch_id);
                    }
                }
                !matches
            });

            let matching_batches: Vec<(u64, Agent, Option<String>)> = flow
                .batches
                .iter()
                .filter(|(batch_id, batch)| {
                    batch.project_id == project_id
                        && (matched_batch_ids.contains(batch_id)
                            || batch.started.contains(&current)
                            || (batch.dispatched.contains(&current_base)
                                && item_id.is_none_or(|id| batch.item_id.as_deref() == Some(id))))
                })
                .map(|(id, batch)| (*id, batch.leader.clone(), batch.item_id.clone()))
                .collect();

            for (batch_id, leader, batch_item) in matching_batches {
                flow.batches.remove(&batch_id);
                if let Some(entries) = flow.deferred_batch_settlements.remove(&batch_id) {
                    for mut entry in entries {
                        entry.outcome = worst_outcome(entry.outcome, RequestOutcome::Failed);
                        upsert_deferred(&mut stopped_settlements, entry);
                    }
                }
                if visited.insert(leader.clone()) {
                    queue.push_back(leader.clone());
                    result.push((leader, batch_item));
                }
            }

            let woken_waiters: Vec<(Agent, Option<String>)> = flow
                .take_deferred_wakes(|pid, wake| pid == project_id && wake.from_agent == current)
                .into_iter()
                .map(|wake| (wake.leader, wake.item_id))
                .collect();
            for (waiter, waiter_item) in woken_waiters {
                if visited.insert(waiter.clone()) {
                    queue.push_back(waiter.clone());
                    result.push((waiter, waiter_item));
                }
            }
        }
    }

    if !removed_db_ids.is_empty() {
        if let Some(db) = app.state::<DbState>().db() {
            for id in removed_db_ids {
                let _ = db.remove_flow_job(id);
            }
        }
    }
    let _ = emit_settlements(app, stopped_settlements);
    result
}

fn push_pending_job(
    app: &AppHandle,
    pending: &mut VecDeque<QueuedJob>,
    key: &SessionKey,
    text: String,
    context: RequestContext,
) {
    let db_id = app
        .state::<DbState>()
        .db()
        .and_then(|db| db.enqueue_flow_job(key.project_id, &key.agent, &text, &context).ok());
    pending.push_back(QueuedJob {
        db_id,
        text,
        context,
        queued_at: Instant::now(),
    });
}

fn start_or_enqueue(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    request: &str,
    context: RequestContext,
) -> Result<bool, FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    if let Some(pending) = flow.pending.get_mut(&key) {
        if context.steer {
            let db_id = app
                .state::<DbState>()
                .db()
                .and_then(|db| db.enqueue_flow_job(key.project_id, &key.agent, request, &context).ok());
            pending.push_front(QueuedJob {
                db_id,
                text: request.to_string(),
                context,
                queued_at: Instant::now(),
            });
        } else {
            push_pending_job(app, pending, &key, request.to_string(), context);
        }
        return Ok(false);
    }
    flow.pending.insert(key, VecDeque::new());
    Ok(true)
}

fn is_batchable_job(job: &QueuedJob) -> bool {
    job.context.batch.is_none()
        && !job.context.parallel
        && job.context.resumed_run.is_none()
        && job.context.reply_to.is_none()
        && !job.context.feedback
}

// Só pedidos do mesmo card e canal viram um turno: o contexto do primeiro (card, canal) vale para todos.
fn joins_queued_job(first: &QueuedJob, next: &QueuedJob) -> bool {
    is_batchable_job(next)
        && next.context.item_id == first.context.item_id
        && next.context.channel_id == first.context.channel_id
}

fn drain_next_jobs_with_db(
    db: Option<&crate::db::Db>,
    state: &AppState,
    key: SessionKey,
) -> Result<Vec<QueuedJob>, FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let mut drained = Vec::new();
    let take_from = |deque: &mut VecDeque<QueuedJob>, out: &mut Vec<QueuedJob>| {
        if let Some(first) = deque.pop_front() {
            let batchable = is_batchable_job(&first);
            out.push(first);
            if batchable {
                while deque.front().is_some_and(|next| joins_queued_job(&out[0], next)) {
                    if let Some(next) = deque.pop_front() {
                        out.push(next);
                    }
                }
            }
        }
    };
    if let Some(deque) = flow.pending.get_mut(&key) {
        take_from(deque, &mut drained);
    }
    if drained.is_empty() {
        if let Some((base_name, _)) = replica_of(key.agent.as_str()) {
            if let Some(base_agent) = Agent::from_stored(base_name) {
                let base_key = SessionKey {
                    project_id: key.project_id,
                    agent: base_agent,
                };
                if let Some(deque) = flow.pending.get_mut(&base_key) {
                    take_from(deque, &mut drained);
                }
            }
        }
    }
    if !drained.is_empty() {
        if let Some(db) = db {
            for job in &drained {
                if let Some(db_id) = job.db_id {
                    let _ = db.remove_flow_job(db_id);
                }
            }
        }
    } else {
        flow.pending.remove(&key);
        flow.running.remove(&key);
        flow.active_delegations
            .retain(|(project_id, agent, _), _| !(*project_id == key.project_id && agent == &key.agent));
    }
    Ok(drained)
}

fn combine_queued_jobs(locale: Locale, mut jobs: Vec<QueuedJob>) -> (QueuedJob, Vec<u64>) {
    if jobs.len() <= 1 {
        return (jobs.remove(0), Vec::new());
    }
    let total = jobs.len().to_string();
    let sections: Vec<String> = jobs
        .iter()
        .enumerate()
        .map(|(index, job)| {
            let header = crate::i18n::format(
                locale,
                QUEUED_SECTION_HEADER,
                &[("number", &(index + 1).to_string())],
            );
            format!("{header}\n{}", job.text.trim())
        })
        .collect();
    let extra_run_ids = jobs.iter().skip(1).filter_map(|job| job.context.run_id).collect();
    let combined_text = crate::i18n::format(
        locale,
        QUEUED_COMBINED_TEXT,
        &[("total", &total), ("requests", &sections.join("\n\n---\n\n"))],
    );
    let mut primary = jobs.remove(0);
    primary.text = combined_text;
    // O texto junto traz o cabeçalho do app e vários pedidos: não serve como pedido literal do card.
    primary.context.user_authored = false;
    (primary, extra_run_ids)
}

#[cfg(test)]
fn next_job(state: &AppState, key: SessionKey) -> Result<Option<QueuedJob>, FlowError> {
    Ok(drain_next_jobs_with_db(None, state, key)?.into_iter().next())
}

// Começar a executar um card ou etapa o põe em In progress com as etiquetas de andamento; o quadro é avisado na hora.
// Cards em A fazer (Backlog), triagem ou com plano não aprovado permanecem onde estão até aprovação ou pedido explícito de execução.
fn start_item_work(
    app: &AppHandle,
    project_id: i64,
    item_id: Option<&str>,
    request: &str,
) -> Result<(), FlowError> {
    let Some(item_id) = item_id else {
        return Ok(());
    };
    let state = app.state::<DbState>();
    let db = state.require().map_err(|source| FlowError::CardStart {
        item_id: item_id.to_string(),
        source,
    })?;
    if let Ok(card) = db.read_card(project_id, item_id) {
        let explicit_run = request.trim_start().starts_with(RUN_ITEM_PREFIX);
        if card.state == "proposto" && explicit_run {
            let _ = db.approve_proposed_plan(project_id, item_id);
        } else {
            let unapproved = matches!(card.state.as_str(), "triagem" | "gerando" | "proposto");
            let in_backlog = card.column.as_deref() == Some("Backlog");
            if unapproved || (in_backlog && !explicit_run) {
                return Ok(());
            }
        }
    }
    db.start_card(project_id, item_id).map_err(|source| FlowError::CardStart {
        item_id: item_id.to_string(),
        source,
    })?;
    emit_backlog_changed(app, project_id)
}

fn set_running_item(
    state: &AppState,
    key: &SessionKey,
    item_id: Option<&str>,
) -> Result<(), FlowError> {
    let mut flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    match item_id {
        Some(id) => flow.running.insert(key.clone(), id.to_string()),
        None => flow.running.remove(key),
    };
    Ok(())
}

pub(crate) struct ActiveInstance {
    pub(crate) project_id: i64,
    pub(crate) agent: Agent,
    pub(crate) item_id: Option<String>,
}

// Fluxos em andamento em todos os projetos; réplicas são as que têm sufixo -<n> no id.
pub(crate) fn all_active_instances(state: &AppState) -> Result<Vec<ActiveInstance>, FlowError> {
    let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    Ok(flow
        .pending
        .keys()
        .map(|key| ActiveInstance {
            project_id: key.project_id,
            agent: key.agent.clone(),
            item_id: flow.running.get(key).cloned(),
        })
        .collect())
}

pub(crate) fn active_instances(
    state: &AppState,
    project_id: i64,
) -> Result<Vec<ActiveInstance>, FlowError> {
    Ok(all_active_instances(state)?
        .into_iter()
        .filter(|instance| instance.project_id == project_id)
        .collect())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueuedJobMetric {
    pub(crate) project_id: i64,
    pub(crate) agent: String,
    pub(crate) item_id: Option<String>,
    pub(crate) wait_ms: u64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WaitingDelegationMetric {
    pub(crate) project_id: i64,
    pub(crate) agent: String,
    pub(crate) item_id: Option<String>,
    pub(crate) wait_ms: u64,
    pub(crate) reason: WaitingReason,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueueMetricsSnapshot {
    pub(crate) active_instances: usize,
    pub(crate) total_queued: usize,
    pub(crate) total_waiting: usize,
    pub(crate) queued_jobs: Vec<QueuedJobMetric>,
    pub(crate) waiting_delegations: Vec<WaitingDelegationMetric>,
}

pub(crate) fn queue_metrics(state: &AppState) -> Result<QueueMetricsSnapshot, FlowError> {
    let now = Instant::now();
    let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    let mut queued_jobs = Vec::new();
    for (key, deque) in &flow.pending {
        for job in deque {
            queued_jobs.push(QueuedJobMetric {
                project_id: key.project_id,
                agent: key.agent.to_string(),
                item_id: job.context.item_id.clone(),
                wait_ms: now.saturating_duration_since(job.queued_at).as_millis() as u64,
            });
        }
    }
    let mut waiting_delegations = Vec::new();
    for (&project_id, deque) in &flow.waiting {
        for waiting in deque {
            waiting_delegations.push(WaitingDelegationMetric {
                project_id,
                agent: waiting.base.to_string(),
                item_id: waiting.context.item_id.clone(),
                wait_ms: now.saturating_duration_since(waiting.queued_at).as_millis() as u64,
                reason: waiting.reason,
            });
        }
    }
    Ok(QueueMetricsSnapshot {
        active_instances: flow.pending.len(),
        total_queued: queued_jobs.len(),
        total_waiting: waiting_delegations.len(),
        queued_jobs,
        waiting_delegations,
    })
}

async fn run_flow(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    request: &str,
    context: RequestContext,
    team: &Team,
) -> Result<RequestOutcome, FlowError> {
    let mut request = request.to_string();
    let mut item_id = context.item_id;
    let mut channel_id = context.channel_id;
    let mut parallel = context.parallel;
    let parallel_run = context.run_id;
    let mut batch = context.batch;
    let mut resumed_run = context.resumed_run;
    let mut reply_to = context.reply_to;
    let mut feedback = context.feedback;
    let mut user_authored = context.user_authored;
    let mut outcome: Result<(), FlowError> = Ok(());
    // Só o primeiro exchange é o pedido de quem chamou; os seguintes saem da fila interna.
    let mut first: Option<RequestOutcome> = None;
    let mut current_run: Option<u64> = context.run_id;
    let mut extra_run_ids: Vec<u64> = Vec::new();
    loop {
        let setup: Result<Option<i64>, FlowError> = (|| {
            start_item_work(app, key.project_id, item_id.as_deref(), &request)?;
            set_running_item(state, &key, item_id.as_deref())?;
            register_main_branch(state, key.project_id, item_id.as_deref())?;
            let journal_run = if parallel {
                current_run.or(parallel_run)
            } else {
                current_run
            };
            // A retomada continua no registro original: o started_at antigo mantém a janela do que já foi feito.
            match resumed_run.take() {
                Some(id) => Ok(Some(id)),
                None => begin_run(app, &key, &request, item_id.as_deref(), journal_run),
            }
        })();
        let journal = match setup {
            Ok(journal) => journal,
            Err(error) => {
                let mut failed_runs = Vec::new();
                if let Some(run_id) = current_run {
                    failed_runs.push(run_id);
                }
                failed_runs.extend(extra_run_ids.drain(..));
                let _ = settle_or_defer_runs(
                    app,
                    state,
                    key.project_id,
                    &key.agent,
                    item_id.as_deref(),
                    batch,
                    &failed_runs,
                    RequestOutcome::Failed,
                );
                if let Some(batch_id) = batch {
                    mark_deferred_failed(state, key.project_id, item_id.as_deref(), Some(batch_id));
                    seal_batch(app, state, batch_id);
                }
                return Err(error);
            }
        };
        let mut parallel_result: Option<String> = None;
        let mut batch_finish: Option<(String, Option<TurnActivity>, Option<TurnUsage>)> = None;
        let exchange = if parallel {
            let item = run_parallel_item(
                app,
                state,
                key.clone(),
                &request,
                item_id.as_deref(),
                channel_id,
                current_run.or(parallel_run),
                batch,
                team,
            )
            .await;
            match item {
                Ok((outcome, reply)) => {
                    if batch.is_some() {
                        batch_finish = Some((reply.text, reply.activity, reply.usage));
                    } else {
                        parallel_result = Some(reply.text);
                    }
                    Ok(outcome)
                }
                Err(error) => {
                    if batch.is_some() {
                        batch_finish = Some((error.to_string(), None, None));
                    }
                    Err(error)
                }
            }
        } else {
            run_exchange(
                app,
                state,
                key.clone(),
                &request,
                item_id.as_deref(),
                channel_id,
                team,
                current_run,
                reply_to.as_ref(),
                user_authored,
            )
            .await
        };
        let interrupted_by_user = matches!(&exchange, Err(error) if error.is_interrupted());
        let stopped = match &exchange {
            Ok(TaskOutcome::Finished) => None,
            Ok(_) => Some("a troca terminou sem concluir".to_string()),
            Err(error) => Some(error.user_message().lines().next().unwrap_or_default().to_string()),
        };
        let auto_pause = auto_pause_on_limit(app);
        let (this, limit, paused_mid_flow) = match exchange {
            Ok(TaskOutcome::Finished) => (RequestOutcome::Finished, None, false),
            Ok(TaskOutcome::Paused) => (RequestOutcome::Paused, None, true),
            Ok(_) => (RequestOutcome::Failed, None, false),
            Err(error) if error.is_limit() => {
                if auto_pause {
                    let limit = error.usage_limit().unwrap_or(UsageLimit {
                        window: LimitName::FiveHour,
                        resets_at: 0,
                    });
                    (RequestOutcome::Paused, Some(limit), false)
                } else {
                    outcome = outcome.and(set_agents_idle(app, key.project_id));
                    let limit_info = error.usage_limit();
                    let _ = emit(
                        app,
                        VokiaEvent::UsageLimitFailed {
                            agent: key.agent.clone(),
                            project_id: key.project_id,
                            window: limit_info.map(|l| l.window),
                            resets_at: limit_info.map(|l| l.resets_at).filter(|&r| r > 0),
                            message: error.user_message(),
                            channel_id,
                            item_id: item_id.clone(),
                        },
                    );
                    (RequestOutcome::Failed, None, false)
                }
            }
            Err(error) => {
                outcome = outcome.and(report_failure(app, key.project_id, &error));
                (RequestOutcome::Failed, None, false)
            }
        };
        let is_limit_pause = limit.is_some();
        if let Some(limit) = limit {
            pause_run(app, &key, journal, limit, item_id.as_deref())?;
        } else if paused_mid_flow {
            interrupt_paused_run(app, &key, journal, item_id.as_deref())?;
        } else {
            end_run(app, journal)?;
        }
        let mut run_ids = Vec::new();
        if let Some(run_id) = current_run {
            run_ids.push(run_id);
        }
        run_ids.extend(extra_run_ids.drain(..));
        settle_or_defer_runs(
            app,
            state,
            key.project_id,
            &key.agent,
            item_id.as_deref(),
            batch,
            &run_ids,
            this,
        )?;
        if let Some((text, activity, usage)) = batch_finish {
            finish_item(app, state, team, batch, &key.agent, text, activity, usage);
        }
        first.get_or_insert(this);
        release_branch(
            app,
            state,
            team,
            &key,
            BranchOutcome {
                item_id: item_id.as_deref(),
                channel_id,
                stopped,
                paused: paused_mid_flow || is_limit_pause,
                parallel,
                batch,
                parallel_result,
                reply_to: reply_to.as_ref(),
                feedback,
                interrupted_by_user,
            },
        )
        .await;
        let drained = drain_next_jobs_with_db(app.state::<DbState>().db(), state, key.clone())?;
        if drained.is_empty() {
            if !is_limit_pause {
                reconcile_waiting(app, state, key.project_id);
                batch::flush_deferred_wake(app, state, key.project_id, &key.agent);
            }
            drain_waiting(app, state, key.project_id);
            return outcome.map(|()| first.unwrap_or(RequestOutcome::Failed));
        }
        let (job, next_extra_runs) = combine_queued_jobs(locale_from_app(app), drained);
        request = job.text;
        current_run = job.context.run_id;
        extra_run_ids = next_extra_runs;
        item_id = job.context.item_id;
        channel_id = job.context.channel_id;
        parallel = job.context.parallel;
        batch = job.context.batch;
        resumed_run = job.context.resumed_run;
        reply_to = job.context.reply_to;
        feedback = job.context.feedback;
        user_authored = job.context.user_authored;
    }
}

// As sessões do projeto ficam reservadas até o fim da mensagem; a ordem fixa evita impasse entre fluxos.
#[allow(clippy::too_many_arguments)] // contexto da troca repassado ao laço de turnos
async fn run_exchange(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    request: &str,
    item_id: Option<&str>,
    channel_id: Option<i64>,
    team: &Team,
    run_id: Option<u64>,
    reply_to: Option<&Agent>,
    user_authored: bool,
) -> Result<TaskOutcome, FlowError> {
    // Lock por instância + card: réplicas, agentes ou cards distintos rodam em paralelo no mesmo projeto.
    let thread_key = format!(
        "agent:{}:{}",
        key.agent,
        item_id.unwrap_or("")
    );
    let task = state.sessions.task_lock(key.project_id, &thread_key);
    let _task_guard = task.lock_owned().await;
    let mut sessions = ExchangeSessions::new(&state.sessions, key.project_id);
    let result = exchange_turns(
        app,
        state,
        key,
        request,
        item_id,
        channel_id,
        &mut sessions,
        team,
        run_id,
        reply_to,
        user_authored,
    )
    .await;
    sessions.release().await;
    result
}

// Pedido com card roda no worktree do card quando a política manda; sem card, na pasta do projeto.
#[allow(clippy::too_many_arguments)]
async fn working_dir(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    item_id: Option<&str>,
    snapshot: Option<&OrchestrationSnapshot>,
    project_dir: &Path,
    is_parallel: bool,
    batch_id: Option<u64>,
) -> Result<PathBuf, FlowError> {
    if let Some(item) = item_id {
        if item.starts_with("quick-") {
            let db_state = app.state::<DbState>();
            if let Some(db) = db_state.db() {
                if let Ok(Some(qr)) = db.get_quick_run(project_id, item) {
                    if let Some(wt_path) = qr.worktree_path.filter(|p| !p.trim().is_empty()) {
                        return Ok(PathBuf::from(wt_path));
                    }
                }
            }
            return Ok(project_dir.to_path_buf());
        }
    }
    let (Some(snapshot), Some(item)) = (snapshot, item_id) else {
        return Ok(project_dir.to_path_buf());
    };
    let root = worktree::project_worktrees_dir(
        &app.path().app_data_dir().map_err(FlowError::ArchivePath)?,
        project_id,
    );
    let db_state = app.state::<DbState>();
    let db = db_state.db();
    let resolved = {
        let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
        resolve_worktree_context(
            db,
            &flow,
            project_id,
            item,
            &root,
            is_parallel,
            batch_id,
        )?
    };
    let policy = policy_of(app, snapshot);
    if !should_use(
        policy_for_card(resolved.workspace_mode.as_deref(), &policy),
        &resolved.context,
        Some(&resolved.target_item_id),
    ) {
        return Ok(project_dir.to_path_buf());
    }
    if !worktree::can_branch(project_dir).await {
        if worktree::is_git_repo(project_dir).await {
            if let Ok(db) = app.state::<DbState>().require() {
                let _ = db.add_card_activity(project_id, item, WORKTREE_WITHOUT_COMMITS);
            }
        }
        return Ok(project_dir.to_path_buf());
    }
    let project = load_project(app, project_id)?;
    let accelerate = worktree::WorktreeAccelerate {
        copy_paths: project.worktree_copy_paths.clone(),
        cache_node: project.worktree_cache_node,
        cache_rust: project.worktree_cache_rust,
    };
    let worktree = match worktree::ensure_with_options(
        project_dir,
        &root,
        &resolved.target_item_id,
        project.setup_command.as_deref(),
        &accelerate,
    )
    .await
    {
        Ok(worktree) => worktree,
        Err(error) => {
            if let Ok(db) = app.state::<DbState>().require() {
                let _ = db.add_card_activity(
                    project_id,
                    item,
                    &format!("Falha no preparo do worktree: {error}"),
                );
            }
            return Err(FlowError::Worktree(error));
        }
    };
    if let Some(db) = db {
        let path_str = worktree.path.to_string_lossy();
        match db.set_item_worktree(
            project_id,
            &resolved.target_item_id,
            Some(path_str.as_ref()),
            Some(&worktree.branch),
        ) {
            Ok(()) => {
                let _ = emit_backlog_changed(app, project_id);
            }
            Err(DbError::BacklogItemNotFound(_)) => {}
            Err(error) => return Err(FlowError::Orchestration(error)),
        }
    }
    Ok(worktree.path)
}

fn attachments_dir(app: &AppHandle, project_id: i64) -> Result<PathBuf, FlowError> {
    let data_dir = app.path().app_data_dir().map_err(FlowError::ArchivePath)?;
    attachments::project_dir(&data_dir, project_id).map_err(FlowError::AttachmentsDir)
}

struct ParallelReply {
    text: String,
    activity: Option<TurnActivity>,
    usage: Option<TurnUsage>,
}

// Delegação paralela: a instância responde ao pedido uma vez. Não interpreta nem abre tarefa do projeto, então a tarefa do líder fica intacta.
#[allow(clippy::too_many_arguments)]
async fn run_parallel_item(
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
    super::emit::set_agent_channel(app, key.project_id, &key.agent, channel_id);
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
    let working = working_dir(
        app,
        state,
        key.project_id,
        item_id,
        orchestration.as_ref(),
        &project_dir,
        true,
        batch,
    )
    .await?;
    let (objective, variables) =
        batch_task(state, batch).unwrap_or_else(|| (request.to_string(), Vec::new()));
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

// Resposta da réplica: as delegações dela entram no mesmo lote (a junção espera por elas); o texto vai para a junção.
async fn answer_once(
    exchange: &Exchange<'_>,
    sessions: &mut ExchangeSessions<'_>,
    batch: Option<u64>,
) -> Result<ParallelReply, FlowError> {
    let agent = exchange.key.agent.clone();
    let project_id = exchange.key.project_id;
    let has_mcp_server = exchange.app.state::<McpState>().server().is_some();
    let transport = super::fallback::effective_tool_transport_for(
        exchange.app,
        exchange.state,
        exchange.team,
        &agent,
        Some(exchange.project.level),
    );
    let tool_mode = if !has_mcp_server {
        super::prompts::ToolPromptMode::None
    } else {
        match transport {
            crate::providers::ToolTransport::McpNative => super::prompts::ToolPromptMode::Mcp,
            crate::providers::ToolTransport::VokiaCli => {
                if super::adapters::resolve_vokia_cli_path().is_some() {
                    super::prompts::ToolPromptMode::VokiaCli
                } else {
                    super::prompts::ToolPromptMode::None
                }
            }
            crate::providers::ToolTransport::None => super::prompts::ToolPromptMode::None,
        }
    };
    let with_tools = tool_mode != super::prompts::ToolPromptMode::None;
    let card = exchange.card_context();
    let locale = crate::i18n::locale_from_app(exchange.app);
    let prompts = with_cache(exchange.state, project_id, |cache| {
        Ok(StepPrompts::build(
            cache,
            exchange.definition,
            &agent,
            exchange.request,
            tool_mode,
            card.as_deref(),
            locale,
        ))
    })?
    .with_note(plan_approval::mode_note(exchange.app, project_id, tool_mode, locale));
    let turn_started = Instant::now();
    let mut reply = match ask_step(exchange, sessions, &agent, &prompts).await {
        Ok(reply) => reply,
        Err(error) => {
            if error.is_limit() || error.is_cli_failure() {
                let _ = super::emit::emit_error_message(
                    exchange.app,
                    project_id,
                    Speaker::from(agent.clone()),
                    exchange.scope(),
                    &error.user_message(),
                );
            }
            return Err(error);
        }
    };
    let turn_duration_ms = turn_started.elapsed().as_millis() as u64;
    if let Some(ref mut turn_usage) = reply.usage {
        turn_usage.duration_ms = Some(turn_duration_ms);
        super::turns::record_turn_usage(exchange, &agent, turn_usage, turn_duration_ms);
    }
    super::turns::record_turn_work_steps(
        exchange,
        &agent,
        reply.activity.as_ref(),
        reply.usage.as_ref().and_then(|u| u.provider.as_deref()),
    );
    let batch_activity = if batch.is_some() {
        reply.activity.clone()
    } else {
        None
    };
    let batch_usage = if batch.is_some() {
        reply.usage.clone()
    } else {
        None
    };
    let read = read_reply(
        with_tools,
        &TextContext {
            app: exchange.app,
            state: exchange.state,
            project_id,
            speaker: &agent,
            item_id: exchange.item_id,
            team: exchange.team,
            user_request: exchange.user_request,
        },
        &reply.text,
    )?;
    let base = base_agent(&agent);
    let snapshot = exchange.orchestration;
    let team = exchange.team;
    if read.cards.changed {
        emit_backlog_changed(exchange.app, project_id)?;
    }
    // Decisões, propostas e confirmações da réplica entram no registro da tarefa, como no líder.
    let decision = reply.outcome.decision.or(read.decision);
    if let Some(decision) = decision {
        open_decision(
            exchange.app,
            exchange.state,
            &agent,
            project_id,
            exchange.item_id,
            exchange.request,
            decision,
        )?;
    }
    let mut shown = read.visible.clone();
    if let Some(proposal) = reply.outcome.proposal {
        emit_message(
            exchange.app,
            project_id,
            Speaker::from(agent.clone()),
            Speaker::User,
            &read.visible,
            exchange.scope(),
            None,
            Some(proposal),
            reply.usage.clone(),
        )?;
        shown = String::new();
    }
    // A réplica também conta um turno da tarefa: o limite do líder vale para ela.
    let turn_limit = batch.and_then(|id| {
        with_batch(exchange.state, id, |open| {
            open.counters.register_turn(&base);
            policy::task_limit_reached(snapshot, &open.counters)
        })
        .flatten()
    });
    let mut notes: Vec<String> = read.rejected;
    // Mesma regra do líder: o que a réplica alterou (MCP ou texto) entra na tarefa e no que volta ao lote.
    let accepted: Vec<Change> = reply
        .outcome
        .variables
        .accepted
        .into_iter()
        .chain(read.applied.accepted)
        .collect();
    let limited = turn_limit.is_some();
    if let Some(motive) = turn_limit {
        open_decision(
            exchange.app,
            exchange.state,
            &agent,
            project_id,
            exchange.item_id,
            exchange.request,
            limit_decision(motive),
        )?;
    }
    let mut delegations: Vec<(Agent, String)> = Vec::new();
    if reply.outcome.delegations.is_empty() {
        delegations.extend(read.delegation.map(|delegation| briefed_text_delegation(exchange, delegation)));
    } else {
        for delegation in reply.outcome.delegations {
            if delegation.intent.notify {
                emit_message(
                    exchange.app,
                    project_id,
                    Speaker::from(agent.clone()),
                    Speaker::from(delegation.agent.clone()),
                    &delegation.request,
                    exchange.scope(),
                    None,
                    None,
                    reply.usage.clone(),
                )?;
                dispatch_notice(
                    exchange.app,
                    exchange.state,
                    snapshot,
                    project_id,
                    &agent,
                    &delegation.agent,
                    &delegation.request,
                    exchange.run_id,
                    exchange.channel_id,
                )?;
            } else {
                delegations.push((delegation.agent, delegation.request));
            }
        }
    }
    let max_parallel = economy::max_parallel_of(exchange.state, snapshot);
    let mut dispatched_any = false;
    for (helper, request) in delegations {
        let name = team.name_of(&helper).to_string();
        if limited {
            notes.push(format!(
                "Delegação para {name} não enviada: limite do mapa atingido."
            ));
            continue;
        }
        // Mesma política e mesmos contadores do líder: sem isso, réplicas poderiam formar ciclo.
        let verdict = batch
            .and_then(|id| {
                with_batch(exchange.state, id, |open| {
                    let passed =
                        edge_passages(exchange.app, project_id, exchange.item_id, &open.counters);
                    policy::check(
                        snapshot,
                        team,
                        &base,
                        &helper,
                        &open.counters,
                        &passed,
                        None,
                    )
                })
            })
            .unwrap_or_else(|| {
                let counters = TaskCounters::default();
                let passed = edge_passages(exchange.app, project_id, exchange.item_id, &counters);
                policy::check(snapshot, team, &base, &helper, &counters, &passed, None)
            });
        let deliveries: Vec<(Agent, Passage)> = match verdict {
            Verdict::Deliver(passage) => {
                let target = passage
                    .routed
                    .as_ref()
                    .map_or_else(|| helper.clone(), |routed| routed.to.clone());
                vec![(target, passage)]
            }
            Verdict::Fork(branches) => branches
                .into_iter()
                .filter_map(|branch| Some((branch.routed.as_ref()?.to.clone(), branch)))
                .collect(),
            Verdict::Refuse(motive) => {
                notes.push(format!("Delegação para {name} recusada: {motive}"));
                continue;
            }
            Verdict::Escalate(motive) => {
                open_decision(
                    exchange.app,
                    exchange.state,
                    &agent,
                    project_id,
                    exchange.item_id,
                    exchange.request,
                    limit_decision(motive),
                )?;
                continue;
            }
        };
        for (target, passage) in deliveries {
            if let Some(id) = batch {
                with_batch(exchange.state, id, |open| {
                    count_passage(&mut open.counters, &base, &target, &passage);
                });
            }
            record_passage(
                exchange.app,
                exchange.run_id,
                project_id,
                exchange.item_id,
                None,
                &agent,
                &target,
                &passage,
            )?;
            let max_instances = snapshot
                .and_then(|snapshot| placement_of(snapshot, &target))
                .map_or(1, |placement| exchange.state.economy.max_instances_of(placement.max_instances));
            let mut context = RequestContext::new(
                exchange.run_id,
                exchange.item_id.map(str::to_string),
                exchange.channel_id,
            );
            context.batch = batch;
            count_branch(exchange.state, project_id, exchange.item_id)?;
            dispatch_request(
                exchange.app,
                exchange.state,
                project_id,
                &target,
                &request,
                context,
                max_instances,
                max_parallel,
            )?;
            dispatched_any = true;
            emit_message(
                exchange.app,
                project_id,
                Speaker::from(agent.clone()),
                Speaker::from(target),
                &request,
                exchange.scope(),
                reply.activity.take(),
                None,
                reply.usage.take(),
            )?;
        }
    }
    let mut parts = vec![shown];
    parts.extend(accepted.iter().filter_map(Change::feed));
    parts.extend(reply.outcome.confirmations);
    parts.extend(read.cards.confirmations);
    parts.extend(notes);
    let text = parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if let Some(id) = batch {
        announce_batch(exchange.app, exchange.state, id);
    } else {
        if !text.is_empty() {
            let _ = emit_message(
                exchange.app,
                project_id,
                Speaker::from(agent.clone()),
                Speaker::User,
                &text,
                exchange.scope(),
                reply.activity.take(),
                None,
                reply.usage.take(),
            );
        }
        if let Some(item_id) = exchange.item_id {
            if !dispatched_any
                && policy::reaches_flow_end(snapshot, &base)
                && !validation::has_pending_card_work(exchange.app, project_id, item_id)
            {
                let _ = mark_flow_end(exchange.state, project_id, item_id, &agent);
            }
        }
    }
    emit_state(
        exchange.app,
        project_id,
        agent,
        AgentState::Idle,
        exchange.item_id,
    )?;
    Ok(ParallelReply {
        text,
        activity: batch_activity,
        usage: batch_usage,
    })
}

pub(crate) fn drain_waiting_for_project(app: &AppHandle, state: &AppState, project_id: i64) {
    drain_waiting(app, state, project_id);
}

// Ao fim de um fluxo, as delegações que esperavam o teto (ou worktree livre) entram enquanto houver vaga.
// Cada espera é tentada uma vez por chamada: a que continua bloqueada volta ao fim da fila.
fn drain_waiting(app: &AppHandle, state: &AppState, project_id: i64) {
    let snapshot = match load_orchestration(app) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            let _ = report_failure(app, project_id, &error);
            return;
        }
    };
    let max_parallel = economy::max_parallel_of(state, snapshot.as_ref());
    let queued = state
        .flow
        .lock()
        .ok()
        .and_then(|flow| flow.waiting.get(&project_id).map(VecDeque::len))
        .unwrap_or(0);
    for _ in 0..queued {
        if !has_room(state, project_id, max_parallel) {
            return;
        }
        let Some(waiting) = take_waiting(state, project_id) else {
            return;
        };
        if is_agent_paused(app, project_id, &waiting.base)
            || task_card::is_item_paused(app, project_id, waiting.context.item_id.as_deref())
        {
            if let Ok(mut flow) = state.flow.lock() {
                flow.waiting.entry(project_id).or_default().push_back(waiting);
            }
            continue;
        }
        let max_instances = snapshot
            .as_ref()
            .and_then(|snapshot| placement_of(snapshot, &waiting.base))
            .map_or(1, |placement| state.economy.max_instances_of(placement.max_instances));
        let item_id = waiting.context.item_id.clone();
        let batch_id = waiting.context.batch;
        let run_id = waiting.context.run_id;
        let base_agent = waiting.base.clone();
        if let Err(error) = start_dispatch(
            app,
            state,
            project_id,
            &waiting.base,
            &waiting.text,
            waiting.context,
            max_instances,
            max_parallel,
            false,
        ) {
            let _ = report_failure(app, project_id, &error);
            if let Some(id) = run_id {
                let _ = settle_or_defer_runs(
                    app,
                    state,
                    project_id,
                    &base_agent,
                    item_id.as_deref(),
                    batch_id,
                    &[id],
                    RequestOutcome::Failed,
                );
            }
            mark_deferred_failed(state, project_id, item_id.as_deref(), batch_id);
            if let Some(item) = item_id.as_deref() {
                close_branch(state, project_id, item, true);
            }
            if let Some(batch) = batch_id {
                seal_batch(app, state, batch);
            }
            if let Some(item) = item_id.as_deref() {
                flush_card_settlements_if_settled(
                    app,
                    state,
                    project_id,
                    item,
                    Some(RequestOutcome::Failed),
                );
            }
            return;
        }
    }
}

// Um card saiu de In progress, possivelmente em outro projeto: toda fila de espera tenta de novo.
pub(super) fn drain_all_waiting(app: &AppHandle, state: &AppState) {
    let projects: Vec<i64> = state
        .flow
        .lock()
        .map(|flow| {
            flow.waiting
                .iter()
                .filter(|(_, queue)| !queue.is_empty())
                .map(|(project_id, _)| *project_id)
                .collect()
        })
        .unwrap_or_default();
    for project_id in projects {
        drain_waiting(app, state, project_id);
    }
}

// Agentes em Waiting (aguardando lote ou decisão humana) não consomem vaga de execução paralela.
fn active_running_count(flow: &crate::state::FlowQueue, project_id: i64) -> i64 {
    flow.pending
        .keys()
        .filter(|key| {
            key.project_id == project_id
                && flow.agent_states.get(&(project_id, key.agent.clone()))
                    != Some(&AgentState::Waiting)
        })
        .count() as i64
}

fn has_room(state: &AppState, project_id: i64, max_parallel: i64) -> bool {
    let Ok(flow) = state.flow.lock() else {
        return false;
    };
    active_running_count(&flow, project_id) < max_parallel
}

fn take_waiting(state: &AppState, project_id: i64) -> Option<WaitingDelegation> {
    let mut flow = state.flow.lock().ok()?;
    flow.waiting.get_mut(&project_id)?.pop_front()
}

// Banco ausente vira None (prompt de antes); erro de leitura do banco interrompe a troca.
pub(super) fn load_orchestration(
    app: &AppHandle,
) -> Result<Option<OrchestrationSnapshot>, FlowError> {
    let state = app.state::<DbState>();
    let Some(db) = state.db() else {
        return Ok(None);
    };
    db.orchestration()
        .map(Some)
        .map_err(FlowError::Orchestration)
}

#[allow(clippy::too_many_arguments)]
async fn exchange_turns(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    request: &str,
    item_id: Option<&str>,
    channel_id: Option<i64>,
    sessions: &mut ExchangeSessions<'_>,
    team: &Team,
    run_id: Option<u64>,
    reply_to: Option<&Agent>,
    user_authored: bool,
) -> Result<TaskOutcome, FlowError> {
    super::emit::set_agent_channel(app, key.project_id, &key.agent, channel_id);
    emit_state(app, key.project_id, key.agent.clone(), AgentState::Sending, item_id)?;
    let channel = find_channel(app, key.project_id, channel_id, team);
    let raw_request = request;
    let request = with_channel_note(request, channel.as_ref());
    let request = request.as_str();
    let project = load_project(app, key.project_id)?;
    let project_dir = project_dir_of(&project)?;
    let attachments_dir = attachments_dir(app, key.project_id)?;
    // Snapshot único da troca: edições feitas durante ela só valem na próxima.
    let orchestration = load_orchestration(app)?;
    let working = working_dir(
        app,
        state,
        key.project_id,
        item_id,
        orchestration.as_ref(),
        &project_dir,
        false,
        None,
    )
    .await?;
    let mut definition = match interpret_task(
        app,
        state,
        request,
        key.clone(),
        team,
        orchestration.as_ref(),
    )
    .await
    {
        Ok(definition) => definition,
        Err(error) => {
            if error.is_limit() || error.is_cli_failure() {
                let _ = super::emit::emit_error_message(
                    app,
                    key.project_id,
                    Speaker::from(key.agent.clone()),
                    MessageScope {
                        channel_id: channel.as_ref().map(|found| found.id),
                        item_id,
                    },
                    &error.user_message(),
                );
            }
            return Err(error);
        }
    };
    definition.participants = placed_participants(
        orchestration.as_ref(),
        std::mem::take(&mut definition.participants),
        &key.agent,
    );
    // Pedido de um card, ou com participantes e regras de tarefa depois do posicionamento, é trabalho de verdade.
    if item_id.is_some() || definition.has_task_structure() {
        definition.promote_to_demand();
    }
    // Ember só orquestra: sem agente técnico na troca, nem lê a pasta. Sem cache: ela é relida a cada exchange.
    let ember_only = key.agent == Agent::ember()
        && definition.participants.iter().all(|participant| *participant == key.agent);
    let context = if ember_only {
        project_context_without_tree(&project)
    } else {
        let tree = scan_structure(&project_dir).await;
        project_context(&project, tree.as_ref())
    };
    if first_speaker(&definition, &key.agent) != key.agent {
        emit_state(app, key.project_id, key.agent.clone(), AgentState::Idle, item_id)?;
    }
    begin_task(app, state, key.project_id, &definition, request)?;
    let mut transcript = vec![format!("{USER_LABEL}: {request}")];
    let access = ProjectAccess {
        dir: &working,
        attachments: &attachments_dir,
        extra_dirs: &[],
        level: project.permission_level,
        builtin_tools: true,
    };
    let exchange = Exchange {
        app,
        state,
        project: access,
        project_context: &context,
        request,
        user_request: user_authored.then_some(raw_request),
        item_id,
        channel_id: channel.as_ref().map(|found| found.id),
        key: key.clone(),
        definition: &definition,
        team,
        orchestration: orchestration.as_ref(),
        run_id,
        reply_to,
    };
    let result = run_turns(&exchange, sessions, &mut transcript).await;
    let outcome = match &result {
        Ok(outcome) => *outcome,
        Err(error) if error.is_limit() && auto_pause_on_limit(app) => TaskOutcome::Paused,
        Err(_) => TaskOutcome::Failed,
    };
    let closed = close_task(state, key.project_id, outcome, transcript);
    result?;
    closed?;
    Ok(outcome)
}

struct FoundChannel {
    id: i64,
    note: String,
}

// Id de canal excluído ou de outro projeto vira "sem canal": o pedido segue normalmente.
fn find_channel(
    app: &AppHandle,
    project_id: i64,
    channel_id: Option<i64>,
    team: &Team,
) -> Option<FoundChannel> {
    let locale = crate::i18n::locale_from_app(app);
    let wanted = channel_id?;
    if wanted == 0 {
        return Some(FoundChannel {
            id: 0,
            note: general_channel_note(locale),
        });
    }
    let channels = app
        .state::<DbState>()
        .db()?
        .list_channels(project_id)
        .ok()?;
    let channel = channels.into_iter().find(|channel| channel.id == wanted)?;
    let member_ids: Vec<Agent> = channel
        .members
        .iter()
        .filter_map(|member| Agent::from_stored(member))
        .filter(|agent| team.profile(agent).is_some())
        .collect();
    let names: Vec<String> = member_ids
        .iter()
        .map(|agent| team.name_of(agent).to_string())
        .collect();
    let outside: Vec<String> = team
        .ids()
        .filter(|agent| !member_ids.contains(agent))
        .filter_map(|agent| {
            team.profile(agent)
                .map(|p| format!("{} ({}: {})", p.name, p.id, p.role))
        })
        .collect();
    let mut note = channel_note(&channel.name, &names, &outside, locale);
    let instructions = channel.instructions.trim();
    if !instructions.is_empty() {
        note.push_str(&format!(
            "\n[Instruções do canal #{}]\n{}",
            channel.name, instructions
        ));
    }
    Some(FoundChannel {
        id: channel.id,
        note,
    })
}

fn with_channel_note(request: &str, channel: Option<&FoundChannel>) -> String {
    match channel {
        Some(found) => format!("{request}\n{}", found.note),
        None => request.to_string(),
    }
}

async fn interpret_task(
    app: &AppHandle,
    state: &AppState,
    request: &str,
    key: SessionKey,
    team: &Team,
    orchestration: Option<&OrchestrationSnapshot>,
) -> Result<TaskDefinition, FlowError> {
    let origin = key.agent;
    let (variable_names, has_running_task) = with_cache(state, key.project_id, |cache| {
        let names: Vec<String> = cache
            .names()
            .into_iter()
            .filter(|name| name != CONVERSATION_VAR)
            .collect();
        Ok((names, cache.has_running_task()))
    })?;
    // Pedido comum não gasta uma chamada ao modelo só para virar definição: o interpretador fica para revezamento e variáveis.
    if !needs_llm_interpreter(request, !variable_names.is_empty()) {
        return Ok(fast_definition(&origin, request, team, !has_running_task));
    }
    let profile = profile_of(team, &origin)?;
    let locale = crate::i18n::locale_from_app(app);
    let names = if variable_names.is_empty() {
        no_names(locale).to_string()
    } else {
        variable_names.join(", ")
    };
    let message = format!(
        "{} Recipient: {}. Existing variables: {names}. Request: {request}",
        team.roster_line(),
        team.name_of(&origin)
    );
    let registered_role = app
        .state::<RoleRegistry>()
        .find(&profile.role)
        .map_err(FlowError::Roles)?;
    let reply = super::fallback::ask_with_fallback(
        app,
        state,
        &origin,
        profile,
        &message,
        &interpreter_role(team, orchestration, registered_role.as_ref(), locale),
    )
    .await?;
    report_limits(app, reply.limits)?;
    Ok(parse_definition(&reply.text, &origin, request, team))
}

pub(super) fn profile_of<'a>(team: &'a Team, agent: &Agent) -> Result<&'a AgentProfile, FlowError> {
    team.profile(agent)
        .ok_or_else(|| FlowError::Team(AgentError::UnknownAgent(agent.to_string())))
}

fn begin_task(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    definition: &TaskDefinition,
    request: &str,
) -> Result<(), FlowError> {
    let archived = with_cache(state, project_id, |cache| {
        let archived = if definition.nova_tarefa {
            cache.archive()
        } else {
            None
        };
        let task = ActiveTask {
            objetivo: definition.objetivo.clone(),
            participants: definition.participants.clone(),
            long_request: long_request_text(request),
            outcome: None,
        };
        cache.start_task(task, definition.variables.clone())?;
        Ok(archived)
    })?;
    match archived {
        Some(record) => archive_task(app, state, record),
        None => Ok(()),
    }
}

fn close_task(
    state: &AppState,
    project_id: i64,
    outcome: TaskOutcome,
    transcript: Vec<String>,
) -> Result<(), FlowError> {
    with_cache(state, project_id, |cache| {
        cache.finish_task(outcome);
        cache.push_conversation(transcript);
        Ok(())
    })
}

pub(crate) fn has_flow(state: &AppState, project_id: Option<i64>) -> Result<bool, FlowError> {
    let flow = state.flow.lock().map_err(|_| FlowError::QueuePoisoned)?;
    Ok(flow
        .pending
        .keys()
        .any(|key| project_id.is_none_or(|id| key.project_id == id)))
}

// Os mapas só recebem inserções e remoções simples; um lock envenenado não deixa estado pela metade.
pub(crate) fn forget_project(state: &AppState, project_id: i64) {
    state
        .cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&project_id);
    state
        .decisions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|_, decision| decision.project_id != project_id);
    let mut flow = state
        .flow
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    flow.agent_states
        .retain(|(pid, _), _| *pid != project_id);
    flow.turn_waiters
        .retain(|key, _| key.project_id != project_id);
    flow.deferred_card_settlements
        .retain(|(pid, _), _| *pid != project_id);
    flow.deferred_batch_settlements.retain(|_, entries| {
        entries.retain(|entry| entry.project_id != project_id);
        !entries.is_empty()
    });
    // Projeto removido: esperas, avisos adiados e pedidos segurados não têm mais destino.
    flow.waiting.remove(&project_id);
    flow.take_deferred_wakes(|pid, _| pid == project_id);
    flow.held_requests.retain(|request| request.project_id != project_id);
    drop(flow);
    task_card::forget_project(state, project_id);
    state.console.forget_project(project_id);
    state.turn_plans.forget_project(project_id);
    state.continuations.cancel_project(project_id);
}

pub fn report_failure(
    app: &AppHandle,
    project_id: i64,
    error: &FlowError,
) -> Result<(), FlowError> {
    // Parada pedida pelo usuário não é falha: nada de alerta de erro.
    if error.is_interrupted() {
        return Ok(());
    }
    stop_with_error(app, project_id, error.user_message())
}

pub(super) fn stop_with_error(
    app: &AppHandle,
    project_id: i64,
    message: String,
) -> Result<(), FlowError> {
    emit(app, VokiaEvent::Error { message })?;
    set_agents_idle(app, project_id)
}

fn set_agents_idle(app: &AppHandle, project_id: i64) -> Result<(), FlowError> {
    let agents = match app.state::<AgentRegistry>().team() {
        Ok(team) => team.ids().cloned().collect(),
        Err(_) => vec![Agent::ember(), Agent::axiom(), Agent::vexa()],
    };
    for agent in agents {
        emit_state(app, project_id, agent, AgentState::Idle, None)?;
    }
    Ok(())
}

pub(crate) async fn restore_flow_queue(app: AppHandle) {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    let Ok(jobs) = db.list_flow_queue() else {
        return;
    };
    if jobs.is_empty() {
        return;
    }
    let mut grouped: HashMap<SessionKey, Vec<crate::db::PersistedFlowJob>> = HashMap::new();
    for job in jobs {
        let key = SessionKey {
            project_id: job.project_id,
            agent: job.agent.clone(),
        };
        grouped.entry(key).or_default().push(job);
    }
    for (key, mut session_jobs) in grouped {
        let head = session_jobs.remove(0);
        let head_id = head.id;
        let head_text = head.text;
        let mut head_context = head.context;
        head_context.batch = None;
        let state = app.state::<AppState>();
        let mut head_to_run: Option<(String, RequestContext)> = None;
        {
            let Ok(mut flow) = state.flow.lock() else {
                continue;
            };
            if let Some(pending) = flow.pending.get_mut(&key) {
                pending.push_back(QueuedJob {
                    db_id: Some(head_id),
                    text: head_text,
                    context: head_context,
                    queued_at: Instant::now(),
                });
                for mut job in session_jobs {
                    job.context.batch = None;
                    pending.push_back(QueuedJob {
                        db_id: Some(job.id),
                        text: job.text,
                        context: job.context,
                        queued_at: Instant::now(),
                    });
                }
            } else {
                let mut deque = VecDeque::new();
                for mut job in session_jobs {
                    job.context.batch = None;
                    deque.push_back(QueuedJob {
                        db_id: Some(job.id),
                        text: job.text,
                        context: job.context,
                        queued_at: Instant::now(),
                    });
                }
                flow.pending.insert(key.clone(), deque);
                head_to_run = Some((head_text, head_context));
            }
        }
        let Some((head_text, head_context)) = head_to_run else {
            continue;
        };
        let _ = db.remove_flow_job(head_id);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            let project_id = key.project_id;
            let item_id = head_context.item_id.clone();
            let batch_id = head_context.batch;
            let run_id = head_context.run_id;
            let team = match app.state::<AgentRegistry>().team() {
                Ok(team) => team,
                Err(error) => {
                    let _ = report_failure(&app, project_id, &FlowError::Team(error));
                    abandon_pre_flow(&app, &state, &key, item_id.as_deref(), batch_id, run_id);
                    return;
                }
            };
            if let Err(error) =
                run_flow(&app, &state, key.clone(), &head_text, head_context, &team).await
            {
                let _ = report_failure(&app, project_id, &error);
                abandon_flow(&app, &state, &key, item_id.as_deref());
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/flow_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/delegation_watchdog_tests.rs"]
mod watchdog_tests;
