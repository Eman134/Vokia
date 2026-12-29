use std::path::Path;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::agents::ensure_agent_exists;
use super::message_refs::append_referenced_messages;
use crate::agents::{Agent, AgentRegistry};
use crate::attachments;
use crate::db::DbState;
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::{self, RequestOutcome};
use crate::state::{AppState, RequestContext};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SendRequestArgs {
    pub text: String,
    pub to: Agent,
    pub project_id: i64,
    pub run_id: Option<u64>,
    pub item_id: Option<String>,
    pub channel_id: Option<i64>,
    pub attachments: Option<Vec<String>>,
    #[serde(default)]
    pub steer: bool,
    #[serde(default)]
    pub user_authored: bool,
    pub worktree_path: Option<String>,
}

// Anexos viram blocos no fim do texto; os que são artefatos entram como cartões antes deles.
fn compose_request_text(
    app: &AppHandle,
    project_id: i64,
    text: String,
    attachment_ids: &[String],
) -> Result<String, String> {
    if attachment_ids.is_empty() {
        return Ok(text);
    }
    let db = app.state::<DbState>();
    let db = db.require().map_err(|error| error.to_string())?;
    let taken = attachments::find_for_send(db, project_id, attachment_ids)
        .map_err(|error| error.to_string())?;
    let artifact_markers = crate::commands::artifact_versions::save_attachments_as_artifacts(
        app, db, project_id, &taken,
    );
    let with_cards = if artifact_markers.is_empty() {
        text
    } else if text.trim().is_empty() {
        artifact_markers.join("\n")
    } else {
        format!("{text}\n{}", artifact_markers.join("\n"))
    };
    Ok(attachments::append_block(&with_cards, &taken))
}

async fn ensure_chosen_worktree(app: &AppHandle, project_id: i64, path: Option<&str>) -> Result<(), String> {
    let Some(path) = path.filter(|path| !path.is_empty()) else {
        return Ok(());
    };
    let locale = locale_from_app(app);
    let project_dir = {
        let db = app.state::<DbState>();
        let db = db.require().map_err(|error| error.to_string())?;
        db.project(project_id).map_err(|error| error.to_string())?.path
    };
    let listed = orchestrator::is_project_worktree(Path::new(&project_dir), path)
        .await
        .map_err(|error| error.display(locale))?;
    if listed {
        return Ok(());
    }
    Err(i18n::format(locale, "commands.team.worktreeNotInProject", &[("path", path)]))
}

pub(crate) async fn send_request_exec(
    app: &AppHandle,
    args: SendRequestArgs,
) -> Result<RequestOutcome, String> {
    let state = app.state::<AppState>();
    ensure_agent_exists(&app.state::<AgentRegistry>(), &args.to)?;
    ensure_chosen_worktree(app, args.project_id, args.worktree_path.as_deref()).await?;
    let attachment_ids = args.attachments.unwrap_or_default();
    let text = compose_request_text(app, args.project_id, args.text, &attachment_ids)?;
    let text = append_referenced_messages(app, args.project_id, text);
    let mut context = RequestContext::new(args.run_id, args.item_id, args.channel_id);
    context.attachments = attachment_ids;
    context.steer = args.steer;
    context.user_authored = args.user_authored;
    context.worktree_path = args.worktree_path;
    match orchestrator::handle_request(app, &state, &text, args.to, args.project_id, context).await
    {
        Ok(outcome) => Ok(outcome),
        Err(error) => {
            orchestrator::report_failure(app, args.project_id, &error)
                .map_err(|emit_error| emit_error.to_string())?;
            Ok(RequestOutcome::Failed)
        }
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)] // argumentos do comando Tauri vêm do front um a um
pub async fn send_request(
    app: AppHandle,
    text: String,
    to: Agent,
    project_id: i64,
    run_id: Option<u64>,
    item_id: Option<String>,
    channel_id: Option<i64>,
    attachments: Option<Vec<String>>,
    steer: Option<bool>,
    user_authored: Option<bool>,
    worktree_path: Option<String>,
) -> Result<RequestOutcome, String> {
    send_request_exec(
        &app,
        SendRequestArgs {
            text,
            to,
            project_id,
            run_id,
            item_id,
            channel_id,
            attachments,
            steer: steer.unwrap_or(false),
            user_authored: user_authored.unwrap_or(false),
            worktree_path,
        },
    )
    .await
}
