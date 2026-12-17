use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::{DbState, InboxAck, InboxKind};

const MS_PER_DAY: i64 = 24 * 60 * 60 * 1000;
const READ_ERROR_RETENTION_DAYS: i64 = 7;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AckInboxItemArgs {
    pub project_id: i64,
    pub kind: InboxKind,
    pub reference: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListInboxAcksArgs {
    #[serde(default)]
    pub project_id: Option<i64>,
}

pub(crate) fn ack_inbox_item_exec(app: &AppHandle, args: AckInboxItemArgs) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.ack_inbox_item(args.project_id, args.kind, &args.reference, &args.detail)
        .map_err(|error| error.to_string())
}

pub(crate) fn list_inbox_acks_exec(
    app: &AppHandle,
    args: ListInboxAcksArgs,
) -> Result<Vec<InboxAck>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.purge_inbox_acks(READ_ERROR_RETENTION_DAYS * MS_PER_DAY)
        .map_err(|error| error.to_string())?;
    db.list_inbox_acks(args.project_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn ack_inbox_item(
    app: AppHandle,
    project_id: i64,
    kind: InboxKind,
    reference: String,
    detail: Option<String>,
) -> Result<(), String> {
    ack_inbox_item_exec(
        &app,
        AckInboxItemArgs { project_id, kind, reference, detail: detail.unwrap_or_default() },
    )
}

#[tauri::command]
pub fn list_inbox_acks(app: AppHandle, project_id: Option<i64>) -> Result<Vec<InboxAck>, String> {
    list_inbox_acks_exec(&app, ListInboxAcksArgs { project_id })
}
