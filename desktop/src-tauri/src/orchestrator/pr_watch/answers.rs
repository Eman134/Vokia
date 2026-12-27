use tauri::{AppHandle, Manager};

use super::linked::find_linked_pr_ref;
use crate::db::DbState;
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::emit::emit_backlog_changed;
use crate::orchestrator::error::FlowError;
use crate::orchestrator::validation;
use crate::state::{AppState, PendingDecision};

pub(super) const REOPEN_OPTION: &str = "orchestrator.prWatch.closedReopen";
pub(super) const ARCHIVE_OPTION: &str = "orchestrator.prWatch.closedArchive";
pub(super) const FIX_MANUALLY_OPTION: &str = "orchestrator.prWatch.fixManually";
// O pedido da decisão marca que ela veio do observador: é por ele que a resposta encontra o efeito dela.
pub(super) const PR_DECISION_REQUEST: &str = "#pr-watch";

pub(crate) fn is_pr_decision(request: &str) -> bool {
    request == PR_DECISION_REQUEST
}

// Devolve false quando a resposta é texto livre: ela segue para o agente como qualquer outra.
pub(crate) async fn apply_answer(
    app: &AppHandle,
    state: &AppState,
    decision: &PendingDecision,
    answer: &str,
) -> Result<bool, FlowError> {
    let Some(item_id) = decision.item_id.as_deref() else {
        return Ok(false);
    };
    let project_id = decision.project_id;
    let db_state = app.state::<DbState>();
    let db = db_state.require()?;
    if i18n::matches_any_locale(FIX_MANUALLY_OPTION, answer) {
        return Ok(true);
    }
    if i18n::matches_any_locale(ARCHIVE_OPTION, answer) {
        db.archive_backlog_item(project_id, item_id)?;
        db.forget_pr_reaction(project_id, item_id)?;
        emit_backlog_changed(app, project_id)?;
        return Ok(true);
    }
    if i18n::matches_any_locale(REOPEN_OPTION, answer) {
        // O PR fechado sai do card: com ele vinculado, o observador voltaria a perguntar em vez de esperar o PR novo.
        if let Some((reference, _)) = find_linked_pr_ref(&db.read_card(project_id, item_id)?.links) {
            db.unlink_git_ref(project_id, item_id, &reference)?;
        }
        db.forget_pr_reaction(project_id, item_id)?;
        let motive = i18n::text(locale_from_app(app), "orchestrator.prWatch.reopenMotive");
        validation::return_task(app, state, project_id, item_id, motive).await?;
        return Ok(true);
    }
    Ok(false)
}
