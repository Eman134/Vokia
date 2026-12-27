use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::commands::ephemeral::{
    resume_ephemeral_after_fallback, resume_ephemeral_from_decision, DecisionReply,
};
use crate::db::{DbError, DbState};
use crate::events::DecisionKind;
use crate::i18n::{self, locale_from_app};
use crate::state::{AppState, PendingDecision, RequestContext};

use super::super::emit::{emit_message, reconcile_waiting, MessageScope};
use super::super::error::{FlowError, RequestOutcome};
use super::super::project_context::project_id_from_choice;
use super::super::validation::{self, VALIDATION_RETURN};
use super::super::{
    advisor, checkpoint, command_consent, decision_store, economy, ephemeral_decision,
    firecrawl_consent, plan_approval, pr_watch, questionnaire, task_card,
};
use super::fast_path::{promote_fast_path, wants_promotion};
use super::intake::{handle_request, release_held};
use super::rules::{answers_without_motive, reply_answers_options};

const DECISION_ANSWERED: &str = "decision_answered";
const DECISION_DISMISSED: &str = "decision_dismissed";
const ORIGINAL_REQUEST_MAX_CHARS: usize = 1500;

// Cada tipo de decisão tem um destino próprio para a resposta; a ordem de `classify` decide quem reconhece primeiro.
enum DecisionRoute {
    DirectFallback(String),
    Ephemeral(String),
    Checkpoint,
    Validation,
    Advisor,
    Economy,
    PlanApproval,
    FastPath,
    PullRequest,
    Questionnaire(String),
    CommandConfirmation,
    Generic,
}

impl DecisionRoute {
    fn classify(
        state: &AppState,
        id: u64,
        decision: &PendingDecision,
        round_text: Option<String>,
    ) -> Result<Self, FlowError> {
        let has_own_effect = decision.kind == DecisionKind::Plano || command_consent::is_pending(state, id)?;
        let room_id = decision.room_id.clone().filter(|_| !has_own_effect);
        let route = if let Some(room_id) = room_id {
            if ephemeral_decision::is_direct_fallback_decision(&decision.request) {
                Self::DirectFallback(room_id)
            } else {
                Self::Ephemeral(room_id)
            }
        } else if checkpoint::is_checkpoint(&decision.request) {
            Self::Checkpoint
        } else if decision.kind == DecisionKind::Validacao {
            Self::Validation
        } else if advisor::is_advisor_decision(&decision.request) {
            Self::Advisor
        } else if economy::is_economy_decision(&decision.request) {
            Self::Economy
        } else if decision.kind == DecisionKind::Plano {
            Self::PlanApproval
        } else if decision.kind == DecisionKind::FastPath {
            Self::FastPath
        } else if pr_watch::is_pr_decision(&decision.request) {
            Self::PullRequest
        } else if let Some(text) = round_text {
            Self::Questionnaire(text)
        } else if command_consent::is_pending(state, id)? {
            Self::CommandConfirmation
        } else {
            Self::Generic
        };
        Ok(route)
    }

    fn recorded_kind(&self) -> Option<&'static str> {
        match self {
            Self::PlanApproval => Some("plan_approval"),
            Self::FastPath => Some("fast_path"),
            Self::PullRequest => Some("pull_request"),
            Self::Questionnaire(_) => Some("questionnaire"),
            Self::CommandConfirmation => Some("command_confirmation"),
            _ => None,
        }
    }
}

pub async fn answer_decision(
    app: &AppHandle,
    state: &AppState,
    id: u64,
    answer: &str,
) -> Result<(), FlowError> {
    let (decision, round_text) = take_answerable(app, state, id, answer)?;
    let project_id = decision.project_id;
    let result = apply_decision_answer(app, state, id, decision, answer, round_text).await;
    release_held(app, state, project_id);
    result
}

// Devolver sem motivo é recusado com a decisão ainda aberta: só some depois de aceita.
fn take_answerable(
    app: &AppHandle,
    state: &AppState,
    id: u64,
    answer: &str,
) -> Result<(PendingDecision, Option<String>), FlowError> {
    let mut decisions = state.decisions.lock().map_err(|_| FlowError::DecisionsPoisoned)?;
    let pending = decisions.get(&id).ok_or(FlowError::UnknownDecision)?;
    if motive_prefix(pending).is_some_and(|prefix| answers_without_motive(answer, prefix)) {
        return Err(DbError::ReturnMotiveRequired.into());
    }
    let round_text = (!pending.questions.is_empty())
        .then(|| questionnaire::answers_text(locale_from_app(app), &pending.title, &pending.questions, answer))
        .transpose()?;
    Ok((decisions.remove(&id).ok_or(FlowError::UnknownDecision)?, round_text))
}

fn motive_prefix(pending: &PendingDecision) -> Option<&'static str> {
    if pending.kind == DecisionKind::Validacao {
        Some(VALIDATION_RETURN)
    } else if pending.kind == DecisionKind::Plano {
        Some(plan_approval::PLAN_ADJUST)
    } else if checkpoint::is_checkpoint(&pending.request) {
        Some(checkpoint::CHECKPOINT_ADJUST)
    } else {
        None
    }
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
    let route = DecisionRoute::classify(state, id, &decision, round_text.clone())?;
    let recorded = serde_json::json!({ "decisionId": id, "kind": route.recorded_kind(), "answer": answer });
    let project_id = decision.project_id;
    let settled = |result: Result<(), FlowError>| {
        reconcile_waiting(app, state, project_id);
        result
    };
    match route {
        DecisionRoute::DirectFallback(room_id) => {
            if let Some(resolved) = ephemeral_decision::parse_direct_fallback_answer(&decision.request, answer) {
                let db_state = app.state::<DbState>();
                let db = db_state.require()?;
                db.update_ephemeral_room_model(
                    &room_id,
                    Some(&resolved.choice.cli),
                    Some(&resolved.choice.model),
                    resolved.choice.reasoning_effort.as_deref(),
                )?;
                let app_handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = resume_ephemeral_after_fallback(
                        app_handle,
                        room_id,
                        resolved.cwd_override,
                    )
                    .await;
                });
            }
            settled(Ok(()))
        }
        DecisionRoute::Ephemeral(room_id) => {
            if firecrawl_consent::is_consent(&decision) {
                firecrawl_consent::apply_answer(app, answer)?;
            }
            let shown = round_text.unwrap_or_else(|| answer.to_string());
            resume_room(app, room_id, &decision.agent, DecisionReply { shown, prompt: None });
            settled(Ok(()))
        }
        DecisionRoute::Checkpoint => settled(checkpoint::apply_answer(app, &decision, answer)),
        DecisionRoute::Validation => settled(answer_validation(app, state, &decision, answer).await),
        DecisionRoute::Advisor => {
            advisor::apply_answer(app, project_id, &decision.request, answer)?;
            settled(Ok(()))
        }
        DecisionRoute::Economy => {
            economy::apply_answer(app, answer)?;
            settled(Ok(()))
        }
        DecisionRoute::PlanApproval => {
            record_decision_event(app, &decision, DECISION_ANSWERED, recorded);
            let text = plan_approval::apply_answer(app, &decision.origin(), answer)?;
            resume_agent(app, state, decision, answer, &text).await
        }
        DecisionRoute::FastPath => {
            record_decision_event(app, &decision, DECISION_ANSWERED, recorded);
            let text = if wants_promotion(answer) {
                let promoted_id = promote_fast_path(app, &decision)?;
                i18n::format(locale_from_app(app), "orchestrator.wake.fastPathPromotedResume", &[("id", &promoted_id)])
            } else {
                i18n::format(locale_from_app(app), "orchestrator.wake.fastPathRunResume", &[("answer", answer)])
            };
            resume_agent(app, state, decision, answer, &text).await
        }
        DecisionRoute::PullRequest => {
            if pr_watch::apply_answer(app, state, &decision, answer).await? {
                record_decision_event(app, &decision, DECISION_ANSWERED, recorded);
                return settled(Ok(()));
            }
            // Texto livre segue ao agente, sem a marca interna no lugar do pedido.
            let decision = PendingDecision { request: String::new(), ..decision };
            answer_generic(app, state, id, decision, answer).await
        }
        DecisionRoute::Questionnaire(text) => {
            record_decision_event(app, &decision, DECISION_ANSWERED, recorded);
            let scope = MessageScope {
                channel_id: decision.channel_id,
                item_id: decision.item_id.as_deref(),
            };
            let _ = emit_message(
                app,
                decision.project_id,
                crate::events::Speaker::User,
                crate::events::Speaker::from(decision.agent.clone()),
                &text,
                scope,
                None,
                None,
                None,
            );
            let text = with_original_request(app, text, &decision.request);
            resume_agent(app, state, decision, answer, &text).await
        }
        DecisionRoute::CommandConfirmation => {
            let answered = command_consent::apply_answer(app, state, id, answer).await?;
            record_decision_event(app, &decision, DECISION_ANSWERED, recorded);
            match answered {
                Some(answered) => {
                    let text = command_consent::resume_text(locale_from_app(app), &answered);
                    resume_requester(app, state, without_deleted_card(app, decision)?, answer, &text).await
                }
                None => settled(Ok(())),
            }
        }
        DecisionRoute::Generic => answer_generic(app, state, id, decision, answer).await,
    }
}

// O comando aprovado pode ter apagado o card da decisão: retomar dentro dele falharia.
fn without_deleted_card(app: &AppHandle, mut decision: PendingDecision) -> Result<PendingDecision, FlowError> {
    let Some(item_id) = decision.item_id.as_deref() else {
        return Ok(decision);
    };
    let db_state = app.state::<DbState>();
    if let Err(DbError::BacklogItemNotFound(_)) = db_state.require()?.read_card(decision.project_id, item_id) {
        decision.item_id = None;
    }
    Ok(decision)
}

async fn answer_generic(
    app: &AppHandle,
    state: &AppState,
    id: u64,
    decision: PendingDecision,
    answer: &str,
) -> Result<(), FlowError> {
    record_decision_event(
        app,
        &decision,
        DECISION_ANSWERED,
        serde_json::json!({ "decisionId": id, "title": decision.title, "answer": answer }),
    );
    if decision.kind == DecisionKind::Consentimento {
        firecrawl_consent::apply_answer(app, answer)?;
    }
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
    let scope = MessageScope {
        channel_id,
        item_id: item_id.as_deref(),
    };
    let _ = emit_message(
        app,
        project_id,
        crate::events::Speaker::User,
        crate::events::Speaker::from(decision.agent.clone()),
        answer,
        scope,
        None,
        None,
        None,
    );
    let text = answered_text(locale_from_app(app), &decision.kind, &decision.title, &decision.detail, answer);
    let text = with_original_request(app, text, &decision.request);
    let mut context = RequestContext::new(None, item_id, channel_id);
    context.silent = true;
    let result = handle_request(app, state, &text, decision.agent, project_id, context).await;
    if !matches!(result, Ok(RequestOutcome::Finished)) {
        reconcile_waiting(app, state, project_id);
        release_held(app, state, project_id);
    }
    result.map(|_| ())
}

// O título costuma ser só a primeira linha da resposta do agente; o que foi de fato perguntado ou aprovado está no detalhe.
fn answered_text(locale: i18n::Locale, kind: &DecisionKind, title: &str, detail: &str, answer: &str) -> String {
    let subject = match detail.trim() {
        "" => format!("\"{title}\""),
        detail => format!("\"{title}\" ({detail})"),
    };
    let key = if *kind == DecisionKind::Aprovacao {
        "orchestrator.wake.approvalAnswered"
    } else {
        "orchestrator.wake.decisionAnswered"
    };
    i18n::format(locale, key, &[("subject", &subject), ("answer", answer)])
}

// Quem retoma pode ser outra instância do agente, sem o histórico: a resposta leva junto o pedido que gerou a pergunta.
fn with_original_request(app: &AppHandle, answer: String, request: &str) -> String {
    let request = request.trim();
    if request.is_empty() {
        return answer;
    }
    let excerpt: String = request.chars().take(ORIGINAL_REQUEST_MAX_CHARS).collect();
    let context = i18n::format(
        locale_from_app(app),
        "orchestrator.wake.decisionOriginalRequest",
        &[("request", &excerpt)],
    );
    format!("{answer}\n\n{context}")
}

// Quando o usuário responde diretamente no fio da conversa, fecha a decisão aberta equivalente naquele escopo.
// Mensagem sobre outro assunto deixa aberta a decisão com opções: ela só fecha com uma das escolhas.
pub(super) fn resolve_from_user_reply(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    recipient: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
    reply: &str,
) {
    let candidate_id = {
        let Ok(decisions) = state.decisions.lock() else {
            return;
        };
        decisions
            .iter()
            .filter(|(_, d)| {
                d.project_id == project_id
                    && d.item_id.as_deref() == item_id
                    && (d.agent == *recipient || (channel_id.is_some() && d.channel_id == channel_id))
                    // Plano e FastPath têm efeitos colaterais (sair do modo planejamento / promover card)
                    // e devem ser respondidos pelo fluxo explícito de decisão, não resolvidos silenciosamente.
                    && matches!(
                        d.kind,
                        DecisionKind::Pergunta
                            | DecisionKind::Escolha
                            | DecisionKind::Aprovacao
                    )
                    && d.questions.iter().all(|question| question.options.is_empty())
                    && reply_answers_options(&d.options, reply)
            })
            .map(|(&id, _)| id)
            .min()
    };
    let Some(id) = candidate_id else {
        return;
    };
    if command_consent::is_pending(state, id).unwrap_or(false) {
        return;
    }
    let removed = state
        .decisions
        .lock()
        .ok()
        .and_then(|mut decisions| decisions.remove(&id));
    if let Some(decision) = removed {
        let _ = decision_store::resolve(app, id, Some(reply));
        crate::shell::sync_user_attention(app, false);
        let _ = super::super::emit::emit(
            app,
            crate::events::VokiaEvent::DecisionResolved {
                id,
                answer: Some(reply.to_string()),
            },
        );
        record_decision_event(
            app,
            &decision,
            DECISION_ANSWERED,
            serde_json::json!({ "decisionId": id, "answer": reply, "via": "conversation" }),
        );
        reconcile_waiting(app, state, project_id);
        release_held(app, state, project_id);
    }
}

// A resposta volta ao agente que perguntou, sem aparecer no chat como mensagem do usuário.
// O comando confirmado pode ter apagado o próprio projeto (delete_project, erase_all_data): aí não há turno a retomar.
async fn resume_agent(
    app: &AppHandle,
    state: &AppState,
    decision: PendingDecision,
    answer: &str,
    text: &str,
) -> Result<(), FlowError> {
    let context = RequestContext::new(None, decision.item_id.clone(), decision.channel_id);
    resume_with(app, state, decision, answer, text, context).await
}

// Quem pediu a confirmação precisa saber o desfecho: sem ele, a mesma ação pedida de novo parece ainda pendente.
async fn resume_requester(
    app: &AppHandle,
    state: &AppState,
    decision: PendingDecision,
    answer: &str,
    text: &str,
) -> Result<(), FlowError> {
    let mut context = RequestContext::new(None, decision.item_id.clone(), decision.channel_id);
    context.same_instance = true;
    resume_with(app, state, decision, answer, text, context).await
}

// Decisão feita numa thread avulsa continua nela: a equipe do projeto não assume o turno.
fn resume_room(app: &AppHandle, room_id: String, agent: &Agent, reply: DecisionReply) {
    let app = app.clone();
    let agent_id = agent.as_str().to_string();
    tauri::async_runtime::spawn(async move {
        let _ = resume_ephemeral_from_decision(app, room_id, agent_id, reply).await;
    });
}

async fn resume_with(
    app: &AppHandle,
    state: &AppState,
    decision: PendingDecision,
    answer: &str,
    text: &str,
    mut context: RequestContext,
) -> Result<(), FlowError> {
    if let Some(room_id) = decision.room_id {
        let reply = DecisionReply { shown: answer.to_string(), prompt: Some(text.to_string()) };
        resume_room(app, room_id, &decision.agent, reply);
        reconcile_waiting(app, state, decision.project_id);
        return Ok(());
    }
    let project_gone = matches!(
        app.state::<DbState>().require()?.project(decision.project_id),
        Err(DbError::ProjectNotFound(_))
    );
    if project_gone {
        reconcile_waiting(app, state, decision.project_id);
        return Ok(());
    }
    context.silent = true;
    let result = handle_request(app, state, text, decision.agent, decision.project_id, context).await;
    if !matches!(result, Ok(RequestOutcome::Finished)) {
        reconcile_waiting(app, state, decision.project_id);
    }
    result.map(|_| ())
}

pub fn dismiss_decision(app: &AppHandle, state: &AppState, id: u64) -> Result<(), FlowError> {
    let decision = {
        let mut decisions = state.decisions.lock().map_err(|_| FlowError::DecisionsPoisoned)?;
        decisions.remove(&id).ok_or(FlowError::UnknownDecision)?
    };
    command_consent::discard(state, id);
    decision_store::resolve(app, id, None)?;
    crate::shell::sync_user_attention(app, false);
    record_decision_event(
        app,
        &decision,
        DECISION_DISMISSED,
        serde_json::json!({ "decisionId": id, "title": decision.title }),
    );
    if let Some(item_id) = decision.item_id.as_deref() {
        task_card::schedule_publish(app, decision.project_id, item_id);
    }
    reconcile_waiting(app, state, decision.project_id);
    release_held(app, state, decision.project_id);
    Ok(())
}

fn record_decision_event(app: &AppHandle, decision: &PendingDecision, kind: &str, payload: serde_json::Value) {
    let Some(db_state) = app.try_state::<DbState>() else {
        return;
    };
    let Some(db) = db_state.db() else {
        return;
    };
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let _ = db.append_orch_event(
        decision.project_id,
        decision.item_id.as_deref(),
        Some(decision.agent.as_str()),
        kind,
        &payload,
        now_ms,
    );
}

// Validação final: "Concluir" fecha o card sem falar com agente; "Devolver: <motivo>" volta a task ao líder.
async fn answer_validation(
    app: &AppHandle,
    state: &AppState,
    decision: &PendingDecision,
    answer: &str,
) -> Result<(), FlowError> {
    let item_id = decision.item_id.as_deref().ok_or(FlowError::UnknownDecision)?;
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
