use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::{ConversationKind, DbState, UnreadConversation};
use crate::i18n::{self, locale_from_app};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListUnreadArgs {
    #[serde(default)]
    pub project_id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MarkConversationReadArgs {
    #[serde(default)]
    pub project_id: Option<i64>,
    pub kind: ConversationKind,
    pub reference: String,
    #[serde(default)]
    pub read_until: Option<i64>,
}

pub(crate) fn list_unread_exec(app: &AppHandle, args: ListUnreadArgs) -> Result<Vec<UnreadConversation>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_unread(args.project_id).map_err(|error| error.to_string())
}

pub(crate) fn mark_conversation_read_exec(app: &AppHandle, args: MarkConversationReadArgs) -> Result<(), String> {
    if args.project_id.is_none() && args.kind != ConversationKind::Room {
        return Err(i18n::text(locale_from_app(app), "commands.unread.projectRequired").to_string());
    }
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.mark_conversation_read(args.project_id, args.kind, &args.reference, args.read_until)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn list_unread(app: AppHandle, args: ListUnreadArgs) -> Result<Vec<UnreadConversation>, String> {
    tauri::async_runtime::spawn_blocking(move || list_unread_exec(&app, args))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn mark_conversation_read(app: AppHandle, args: MarkConversationReadArgs) -> Result<(), String> {
    mark_conversation_read_exec(&app, args)
}
