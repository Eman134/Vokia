use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::shared::stop_project_work;
use crate::commands::attachments;
use crate::db::{ClearConversationScope, DbError, DbState};
use crate::i18n::{self, locale_from_app};
use crate::orchestrator;
use crate::state::AppState;

const SCOPE_ALL: &str = "all";
// Um tipo desconhecido apagaria o projeto inteiro no banco: só estes passam.
const CLEAR_SCOPE_KINDS: [&str; 5] = [SCOPE_ALL, "general", "channel", "thread", "triage"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClearConversationArgs {
    pub project_id: i64,
    #[serde(default)]
    pub scope: Option<ClearConversationScope>,
}

fn clears_everything(scope: Option<&ClearConversationScope>) -> bool {
    scope
        .and_then(|s| s.kind.as_deref())
        .is_none_or(|kind| kind == SCOPE_ALL)
}

pub(crate) async fn clear_conversation_exec(
    app: &AppHandle,
    args: ClearConversationArgs,
) -> Result<(), String> {
    if let Some(kind) = args.scope.as_ref().and_then(|s| s.kind.as_deref()) {
        if !CLEAR_SCOPE_KINDS.contains(&kind) {
            return Err(i18n::format(locale_from_app(app), "commandsExt.projects.unknownScope", &[("scope", kind)]));
        }
    }
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let app_state = app.state::<AppState>();
    let is_all = clears_everything(args.scope.as_ref());
    if is_all
        && orchestrator::has_flow(&app_state, Some(args.project_id))
            .map_err(|error| error.to_string())?
    {
        return Err(DbError::ProjectBusy.to_string());
    }
    if is_all {
        stop_project_work(&app_state, args.project_id).await;
    }
    let review_snapshot = orchestrator::capture_review_snapshot(db, args.project_id);
    db.clear_messages_scoped(args.project_id, args.scope.as_ref())
        .map_err(|error| error.to_string())?;
    if !review_snapshot.messages.is_empty() || !review_snapshot.work_steps.is_empty() {
        orchestrator::schedule_memory_review(
            app,
            args.project_id,
            orchestrator::ReviewTrigger::ClearConversation,
            None,
            None,
            Some(review_snapshot),
        );
    }
    attachments::purge_sent_files(app, db, args.project_id);
    if is_all {
        orchestrator::forget_project(&app_state, args.project_id);
    }
    Ok(())
}

#[tauri::command]
pub async fn clear_conversation(
    app: AppHandle,
    project_id: i64,
    scope: Option<ClearConversationScope>,
) -> Result<(), String> {
    clear_conversation_exec(&app, ClearConversationArgs { project_id, scope }).await
}
