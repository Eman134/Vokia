use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::orchestrator;
use crate::permissions::{Answer, PermissionError};
use crate::state::AppState;

const PERMISSION_REASON_MAX_CHARS: usize = 500;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnswerPermissionArgs {
    pub id: String,
    pub allow: bool,
    pub always: bool,
    #[serde(default)]
    pub root: bool,
    pub reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnswerDecisionArgs {
    pub id: u64,
    pub answer: String,
    #[serde(default)]
    pub room_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DismissDecisionArgs {
    pub id: u64,
}

// Corta por caracteres, não por bytes, para não partir UTF-8.
fn clean_reason(reason: Option<String>) -> Option<String> {
    let text: String = reason?
        .trim()
        .chars()
        .take(PERMISSION_REASON_MAX_CHARS)
        .collect();
    (!text.is_empty()).then_some(text)
}

pub(crate) fn answer_permission_exec(
    app: &AppHandle,
    args: AnswerPermissionArgs,
) -> Result<(), String> {
    let answer = if args.allow {
        Answer::Allow {
            always: args.always,
            root: args.root,
        }
    } else {
        Answer::Deny {
            reason: clean_reason(args.reason),
        }
    };
    match app.state::<AppState>().permissions.answer(&args.id, answer) {
        // A outra superfície já decidiu ou o pedido expirou: nada a mostrar.
        Ok(()) | Err(PermissionError::Unknown) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) async fn answer_decision_exec(
    app: &AppHandle,
    args: AnswerDecisionArgs,
) -> Result<(), String> {
    orchestrator::answer_decision_in_room(
        app,
        &app.state::<AppState>(),
        args.id,
        &args.answer,
        args.room_id.as_deref(),
    )
    .await
    .map_err(|error| error.to_string())
}

pub(crate) fn dismiss_decision_exec(
    app: &AppHandle,
    args: DismissDecisionArgs,
) -> Result<(), String> {
    orchestrator::dismiss_decision(app, &app.state::<AppState>(), args.id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn answer_permission(
    app: AppHandle,
    id: String,
    allow: bool,
    always: bool,
    root: Option<bool>,
    reason: Option<String>,
) -> Result<(), String> {
    answer_permission_exec(
        &app,
        AnswerPermissionArgs {
            id,
            allow,
            always,
            root: root.unwrap_or_default(),
            reason,
        },
    )
}

#[tauri::command]
pub async fn answer_decision(
    app: AppHandle,
    id: u64,
    answer: String,
    room_id: Option<String>,
) -> Result<(), String> {
    answer_decision_exec(&app, AnswerDecisionArgs { id, answer, room_id }).await
}

#[tauri::command]
pub fn dismiss_decision(app: AppHandle, id: u64) -> Result<(), String> {
    dismiss_decision_exec(&app, DismissDecisionArgs { id })
}
