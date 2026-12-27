use tauri::{AppHandle, Manager};

use crate::commands::ephemeral::resume_ephemeral_after_fallback;
use crate::db::DbState;
use crate::state::{AppState, PendingDecision, RequestContext};

use super::super::emit::reconcile_waiting;
use super::super::error::{FlowError, RequestOutcome};
use super::super::fallback::accept_switch;
use super::intake::handle_request;

// O usuário escolheu onde continuar: a thread ou a equipe refaz o pedido no provedor escolhido.
pub(super) async fn switch_provider(
    app: &AppHandle,
    state: &AppState,
    decision: PendingDecision,
    answer: &str,
) -> Result<(), FlowError> {
    let Some(accepted) = accept_switch(app, state, &decision.agent, &decision.request, answer) else {
        return Ok(());
    };
    if let Some(room_id) = decision.room_id {
        if !accepted.by_agent {
            app.state::<DbState>().require()?.update_ephemeral_room_model(
                &room_id,
                Some(&accepted.choice.cli),
                Some(&accepted.choice.model),
                accepted.choice.reasoning_effort.as_deref(),
            )?;
        }
        let agent = accepted.by_agent.then(|| decision.agent.clone());
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = resume_ephemeral_after_fallback(app, room_id, agent, accepted.cwd_override).await {
                crate::diagnostics::log_warn!("[provider_switch] {error}");
            }
        });
        return Ok(());
    }
    let Some(request) = accepted.request else {
        return Ok(());
    };
    let mut context = RequestContext::new(None, decision.item_id, decision.channel_id);
    context.silent = true;
    let result = handle_request(app, state, &request, decision.agent, decision.project_id, context).await;
    if !matches!(result, Ok(RequestOutcome::Finished)) {
        reconcile_waiting(app, state, decision.project_id);
    }
    result.map(|_| ())
}
