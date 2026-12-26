use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::ephemeral_runtime::{
    clear_ephemeral_in_flight, mark_ephemeral_in_flight, InFlightEphemeralTurn,
};
use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::state::AppState;

use super::room_turn::{RoomMessage, RoomTurn};
use super::EphemeralTurnResult;

// `shown` é o que o usuário respondeu; `prompt`, quando existe, é o texto que o agente recebe no lugar dele.
pub(crate) struct DecisionReply {
    pub shown: String,
    pub prompt: Option<String>,
}

pub(crate) async fn resume_ephemeral_from_decision(
    app: AppHandle,
    room_id: String,
    agent_id: String,
    reply: DecisionReply,
) -> Result<EphemeralTurnResult, String> {
    let message = RoomMessage {
        room_id,
        text: format!("@{agent_id} {}", reply.shown),
        prompt: reply.prompt,
        cwd_override: None,
        recorded: false,
    };
    execute_ephemeral_turn(&app, message, None).await
}

pub(crate) async fn resume_interrupted_ephemeral_turn(
    app: AppHandle,
    turn: InFlightEphemeralTurn,
) -> Result<EphemeralTurnResult, String> {
    let message = RoomMessage {
        room_id: turn.room_id,
        text: turn.text,
        prompt: None,
        cwd_override: turn.cwd_override,
        recorded: true,
    };
    execute_ephemeral_turn(&app, message, turn.execution_mode).await
}

#[tauri::command]
pub async fn send_ephemeral_turn(
    app: AppHandle,
    room_id: String,
    text: String,
    cwd_override: Option<String>,
    execution_mode: Option<ExecutionMode>,
) -> Result<EphemeralTurnResult, String> {
    let message = RoomMessage { room_id, text, prompt: None, cwd_override, recorded: false };
    execute_ephemeral_turn(&app, message, execution_mode).await
}

pub(super) async fn execute_ephemeral_turn(
    app: &AppHandle,
    mut message: RoomMessage,
    execution_mode: Option<ExecutionMode>,
) -> Result<EphemeralTurnResult, String> {
    message.text = message.text.trim().to_string();
    if message.text.is_empty() {
        return Err(i18n::text(locale_from_app(app), "ephemeral.emptyMessage").to_string());
    }
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    let room_id = message.room_id.clone();
    let turn = RoomTurn::open(app, db, &message)?;

    // O modo escolhido vale só para esta thread; sem escolha, ela segue o do projeto.
    let permissions = &app.state::<AppState>().permissions;
    let origin = ExecutionOrigin::room(turn.project_id(), &room_id);
    if let Some(mode) = execution_mode {
        permissions.set_mode(app, origin.clone(), mode).map_err(|error| error.to_string())?;
    }
    mark_ephemeral_in_flight(
        app,
        InFlightEphemeralTurn {
            room_id: room_id.clone(),
            text: message.text.clone(),
            cwd_override: message.cwd_override.clone(),
            execution_mode: Some(permissions.mode(app, &origin)),
        },
    );
    let result = turn.run(&message).await;
    clear_ephemeral_in_flight(app, &room_id);
    result
}
