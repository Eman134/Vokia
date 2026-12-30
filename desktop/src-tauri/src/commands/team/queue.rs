use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::agents::ensure_agent_exists;
use crate::agents::{Agent, AgentRegistry};
use crate::attachments::Attachment;
use crate::db::{Db, DbError, DbState, QueueScope, QueuedRequestRecord};
use crate::i18n::{self, locale_from_app};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuedRequestView {
    #[serde(flatten)]
    pub record: QueuedRequestRecord,
    pub attachment_items: Vec<Attachment>,
}

impl QueuedRequestView {
    fn load(db: &Db, record: QueuedRequestRecord) -> Result<Self, DbError> {
        let attachment_items = db.find_attachments(record.project_id, &record.attachments)?;
        Ok(Self { record, attachment_items })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EnqueueQueuedRequestArgs {
    pub project_id: i64,
    pub to: Agent,
    pub text: String,
    pub channel_id: Option<i64>,
    pub item_id: Option<String>,
    pub attachments: Option<Vec<String>>,
    #[serde(default)]
    pub user_authored: bool,
    pub worktree_path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateQueuedRequestArgs {
    pub id: i64,
    pub text: String,
    pub attachments: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoveQueuedRequestArgs {
    pub id: i64,
    pub direction: String,
    pub scope: Option<QueueScope>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemoveQueuedRequestArgs {
    pub id: i64,
}

pub(crate) fn list_queued_requests_exec(app: &AppHandle) -> Result<Vec<QueuedRequestView>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let records = db.list_queued_requests().map_err(|error| error.to_string())?;
    records
        .into_iter()
        .map(|record| QueuedRequestView::load(db, record))
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())
}

pub(crate) fn enqueue_queued_request_exec(
    app: &AppHandle,
    args: EnqueueQueuedRequestArgs,
) -> Result<QueuedRequestRecord, String> {
    if args.to == Agent::ember() {
        return Err(i18n::text(locale_from_app(app), "commands.team.emberNoQueue").to_string());
    }
    ensure_agent_exists(&app.state::<AgentRegistry>(), &args.to)?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let attachments = args.attachments.unwrap_or_default();
    db.enqueue_queued_request(
        args.project_id,
        &args.to,
        &args.text,
        args.channel_id,
        args.item_id.as_deref(),
        &attachments,
        args.user_authored,
        args.worktree_path.as_deref(),
    )
    .map_err(|error| error.to_string())
}

pub(crate) fn update_queued_request_exec(
    app: &AppHandle,
    args: UpdateQueuedRequestArgs,
) -> Result<bool, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.update_queued_request(args.id, &args.text, args.attachments.as_deref())
        .map_err(|error| error.to_string())
}

pub(crate) fn move_queued_request_exec(
    app: &AppHandle,
    args: MoveQueuedRequestArgs,
) -> Result<bool, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.move_queued_request(args.id, &args.direction, args.scope.unwrap_or_default())
        .map_err(|error| error.to_string())
}

pub(crate) fn remove_queued_request_exec(
    app: &AppHandle,
    args: RemoveQueuedRequestArgs,
) -> Result<bool, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.remove_queued_request(args.id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_queued_requests(app: AppHandle) -> Result<Vec<QueuedRequestView>, String> {
    list_queued_requests_exec(&app)
}

#[tauri::command]
pub fn enqueue_queued_request(
    app: AppHandle,
    project_id: i64,
    to: Agent,
    text: String,
    channel_id: Option<i64>,
    item_id: Option<String>,
    attachments: Option<Vec<String>>,
    user_authored: Option<bool>,
    worktree_path: Option<String>,
) -> Result<QueuedRequestRecord, String> {
    enqueue_queued_request_exec(
        &app,
        EnqueueQueuedRequestArgs {
            project_id,
            to,
            text,
            channel_id,
            item_id,
            attachments,
            user_authored: user_authored.unwrap_or(false),
            worktree_path,
        },
    )
}

#[tauri::command]
pub fn update_queued_request(
    app: AppHandle,
    id: i64,
    text: String,
    attachments: Option<Vec<String>>,
) -> Result<bool, String> {
    update_queued_request_exec(&app, UpdateQueuedRequestArgs { id, text, attachments })
}

#[tauri::command]
pub fn move_queued_request(
    app: AppHandle,
    id: i64,
    direction: String,
    scope: Option<QueueScope>,
) -> Result<bool, String> {
    move_queued_request_exec(&app, MoveQueuedRequestArgs { id, direction, scope })
}

#[tauri::command]
pub fn remove_queued_request(app: AppHandle, id: i64) -> Result<bool, String> {
    remove_queued_request_exec(&app, RemoveQueuedRequestArgs { id })
}
