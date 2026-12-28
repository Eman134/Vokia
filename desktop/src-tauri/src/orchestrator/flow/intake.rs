use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::db::DbState;
use crate::events::Speaker;
use crate::session_key::SessionKey;
use crate::state::{AppState, HeldRequest, RequestContext};

use super::super::emit::{emit_message, MessageScope};
use super::super::error::{FlowError, RequestOutcome};
use super::super::project_context::project_dir;
use super::super::runs::{is_agent_paused, RESUME_NOTE};
use super::batch;
use super::chosen_worktree::changes_choice;
use super::dispatch::spawn_flow;
use super::instance_pick::request_instance;
use super::job_queue::start_or_enqueue;
use super::runner::run_flow;
use super::stop::abandon_flow;
use super::waiting::drain_waiting;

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
    handle_request_from(app, state, request, Speaker::User, recipient, project_id, context).await
}

// Decisão pendente no card impede prosseguimento automático até ser respondida ou o usuário mandar seguir.
fn blocked_by_decision(state: &AppState, project_id: i64, from: &Speaker, context: &RequestContext) -> bool {
    if *from == Speaker::User {
        return false;
    }
    let Some(item_id) = context.item_id.as_deref() else {
        return false;
    };
    state.decisions.lock().is_ok_and(|decisions| {
        decisions
            .values()
            .any(|d| d.project_id == project_id && d.item_id.as_deref() == Some(item_id))
    })
}

// Retomada não repete o pedido no feed: o pedido original já está gravado; só avisa quem continua.
// Ping interno silencioso envia o pedido ao agente sem poluir o histórico do chat.
fn publish_request(
    app: &AppHandle,
    project_id: i64,
    from: &Speaker,
    recipient: &Agent,
    request: &str,
    context: &RequestContext,
) -> Result<(), FlowError> {
    if context.silent {
        return Ok(());
    }
    if context.resumed_run.is_some() {
        let scope = MessageScope {
            channel_id: None,
            item_id: context.item_id.as_deref(),
        };
        return emit_message(
            app,
            project_id,
            Speaker::from(recipient.clone()),
            Speaker::User,
            RESUME_NOTE,
            scope,
            None,
            None,
            None,
        );
    }
    let scope = MessageScope {
        channel_id: context.channel_id,
        item_id: context.item_id.as_deref(),
    };
    emit_message(
        app,
        project_id,
        from.clone(),
        Speaker::from(recipient.clone()),
        request,
        scope,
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
    Ok(())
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
        .team_for(crate::i18n::locale_from_app(app))
        .map_err(FlowError::Team)?;
    project_dir(app, project_id)?;
    if blocked_by_decision(state, project_id, &from, &context) {
        hold_request(state, project_id, from, recipient, request, context)?;
        return Ok(RequestOutcome::Queued);
    }
    let from_user = from == Speaker::User && !context.silent;
    // Nova mensagem do usuário cancela imediatamente qualquer continuação automática em curso.
    if from_user {
        state.continuations.cancel_agent(project_id, &recipient);
        super::decisions::resolve_from_user_reply(
            app,
            state,
            project_id,
            &recipient,
            context.item_id.as_deref(),
            context.channel_id,
            request,
        );
    }
    publish_request(app, project_id, &from, &recipient, request, &context)?;
    let enriched_request = if from_user {
        crate::commands::tweet::enrich_request_with_tweets(request).await
    } else {
        None
    };
    let request_for_agent = enriched_request.as_deref().unwrap_or(request);
    let agent = if context.resumed_run.is_none() && !context.same_instance {
        request_instance(app, state, project_id, &recipient, context.item_id.as_deref())
    } else {
        recipient
    };
    let key = SessionKey { project_id, agent };
    if is_agent_paused(app, project_id, &key.agent) {
        // O usuário vê o "pausado" e decide; o pedido de outro agente não pode sumir: espera a despausa.
        if from != Speaker::User {
            // A mensagem já foi para o feed; ao voltar ela não se repete.
            let held = RequestContext {
                silent: true,
                ..context
            };
            hold_request(state, project_id, from, key.agent, request, held)?;
            return Ok(RequestOutcome::Queued);
        }
        return Ok(RequestOutcome::Paused);
    }
    // Um turno em andamento não troca de pasta: a nova escolha espera o próximo.
    if context.steer && !changes_choice(app, project_id, &context) && matches!(state.sessions.steer_active_turn(&key, request_for_agent).await, Ok(true)) {
        return Ok(RequestOutcome::Steered);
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
    let result = run_flow(app, state, key.clone(), request_for_agent, context, &team).await;
    if result.is_err() {
        abandon_flow(app, state, &key, item_id.as_deref());
    }
    result
}
