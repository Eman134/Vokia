// Mensagem do usuário com o agente no meio do turno, num card ou num canal.
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::DbState;
use crate::i18n::{self, locale_from_app};
use crate::session_key::SessionKey;
use crate::state::{AppState, RequestContext};

use super::chosen_worktree::changes_choice;
use super::dispatch::spawn_flow;
use super::job_queue::start_or_enqueue;
use super::super::ephemeral_progress::publish_recap;
use super::super::error::FlowError;
use super::super::runs::is_agent_paused;
use super::super::steer_registry::SteerTarget;

// O turno que recebe a mensagem agora, com o trecho dele já fechado na conversa. Sem ele, o pedido segue para a fila.
pub(super) fn live_turn(
    app: &AppHandle,
    project_id: i64,
    recipient: &Agent,
    context: &RequestContext,
) -> Option<SteerTarget> {
    // Um turno em andamento não troca de pasta: a nova escolha espera o próximo.
    if !context.steer || context.resumed_run.is_some() || changes_choice(app, project_id, context) {
        return None;
    }
    let registry = &app.state::<AppState>().steering;
    let (target, agent) = registry.team_target(project_id, recipient, context.item_id.as_deref(), context.channel_id)?;
    if is_agent_paused(app, project_id, &agent) {
        return None;
    }
    publish_recap(app, app.state::<DbState>().db()?, &target.segment);
    Some(target)
}

pub(super) fn deliver(app: &AppHandle, target: &SteerTarget, request: &str) -> bool {
    let prompt = i18n::format(locale_from_app(app), "ephemeral.steerPrompt", &[("text", request)]);
    target.send(prompt, request)
}

// O que o turno não leu vira o próximo pedido do agente; a mensagem já está na conversa e não se repete.
pub(in crate::orchestrator) fn requeue_steer(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    request: &str,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> Result<(), FlowError> {
    let context = RequestContext {
        silent: true,
        steer: true,
        user_authored: true,
        ..RequestContext::new(None, item_id.map(str::to_string), channel_id)
    };
    if start_or_enqueue(app, state, key.clone(), request, context.clone())? {
        spawn_flow(app, key, request.to_string(), context);
    }
    Ok(())
}
