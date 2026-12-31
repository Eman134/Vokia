use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::card_actions::CardIdActionArgs;
use crate::commands::blocking::run_blocking;
use crate::db::{BacklogItem, DbState};
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::card_diff::{self, CardDiffReport, DiffScope};
use crate::state::AppState;

const IN_PROGRESS_COLUMN: &str = "In progress";
const REVIEW_ACTOR: &str = "usuario";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GetCardDiffArgs {
    pub project_id: i64,
    pub item_id: String,
    #[serde(default)]
    pub scope: DiffScope,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DiffLineComment {
    pub path: String,
    pub line: u32,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReturnCardWithCommentsArgs {
    pub project_id: i64,
    pub item_id: String,
    #[serde(default)]
    pub comments: Vec<DiffLineComment>,
    #[serde(default)]
    pub summary: Option<String>,
}

pub(crate) fn get_card_diff_exec(
    app: &AppHandle,
    args: GetCardDiffArgs,
) -> Result<CardDiffReport, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let card = db
        .read_card(args.project_id, &args.item_id)
        .map_err(|e| e.to_string())?;
    let worktree = card
        .worktree_path
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_default();
    card_diff::compute_card_diff(&worktree, &card.id, args.scope)
}

fn review_feedback_lines(args: &ReturnCardWithCommentsArgs) -> Vec<String> {
    let summary = args
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let comments = args.comments.iter().filter_map(|comment| {
        let text = comment.text.trim();
        (!text.is_empty()).then(|| format!("- `{}:{}`: {}", comment.path, comment.line, text))
    });
    summary
        .map(str::to_string)
        .into_iter()
        .chain(comments)
        .collect()
}

// A devolução volta ao agente do card como um novo pedido, em segundo plano.
fn resend_to_card_author(app: &AppHandle, item: &BacklogItem, project_id: i64, prompt: String) {
    let author =
        crate::agents::Agent::from_stored(&item.who).unwrap_or_else(crate::agents::Agent::argo);
    let app = app.clone();
    let item_id = item.id.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let ctx = crate::state::RequestContext::new(None, Some(item_id), None);
        let _ = crate::orchestrator::handle_request_from(
            &app,
            &state,
            &prompt,
            crate::events::Speaker::User,
            author,
            project_id,
            ctx,
        )
        .await;
    });
}

pub(crate) fn return_card_with_comments_exec(
    app: &AppHandle,
    args: ReturnCardWithCommentsArgs,
) -> Result<String, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let item = db
        .read_card(args.project_id, &args.item_id)
        .map_err(|e| e.to_string())?;
    let lines = review_feedback_lines(&args);
    let locale = locale_from_app(app);
    if lines.is_empty() {
        return Err(i18n::text(locale, "commandsExt.delivery.returnReasonRequired").to_string());
    }
    let body = i18n::format(
        locale,
        "commandsExt.delivery.reviewReturnedNote",
        &[
            ("id", &item.id),
            ("title", &item.title),
            ("comments", &lines.join("\n")),
        ],
    );
    if item.column.as_deref() != Some(IN_PROGRESS_COLUMN) {
        db.advance_card(args.project_id, &item.id, IN_PROGRESS_COLUMN)
            .map_err(|e| e.to_string())?;
    }
    let _ = db.add_card_activity(args.project_id, &item.id, &body);
    let _ = crate::orchestrator::emit_backlog_changed(app, args.project_id);
    resend_to_card_author(app, &item, args.project_id, body.clone());
    Ok(body)
}

pub(crate) fn accept_card_review_exec(
    app: &AppHandle,
    args: CardIdActionArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    db.close_card(args.project_id, &args.item_id, REVIEW_ACTOR)
        .map_err(|e| e.to_string())?;
    let note = i18n::format(
        locale_from_app(app),
        "commandsExt.delivery.reviewAcceptedNote",
        &[("id", &args.item_id)],
    );
    let _ = db.add_card_activity(args.project_id, &args.item_id, &note);
    crate::orchestrator::clear_obsolete_card_wakes(
        app,
        &app.state::<crate::state::AppState>(),
        args.project_id,
        &args.item_id,
    );
    crate::orchestrator::schedule_done_cleanup(app, args.project_id, &args.item_id);
    let _ = crate::orchestrator::emit_backlog_changed(app, args.project_id);
    Ok(())
}

#[tauri::command]
pub async fn get_card_diff(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    scope: Option<DiffScope>,
) -> Result<CardDiffReport, String> {
    let args = GetCardDiffArgs {
        project_id,
        item_id,
        scope: scope.unwrap_or_default(),
    };
    let worker = app.clone();
    run_blocking(&app, "commandsExt.delivery.cardDiffFailed", move || {
        get_card_diff_exec(&worker, args)
    })
    .await
}

#[tauri::command]
pub async fn return_card_with_comments(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    comments: Vec<DiffLineComment>,
    summary: Option<String>,
) -> Result<String, String> {
    return_card_with_comments_exec(
        &app,
        ReturnCardWithCommentsArgs {
            project_id,
            item_id,
            comments,
            summary,
        },
    )
}

#[tauri::command]
pub async fn accept_card_review(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<(), String> {
    accept_card_review_exec(
        &app,
        CardIdActionArgs {
            project_id,
            item_id,
        },
    )
}
