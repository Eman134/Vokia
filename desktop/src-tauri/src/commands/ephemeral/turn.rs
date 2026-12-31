use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::db::{DbState, EphemeralMessage};
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::ephemeral_progress::{publish_recap, resume_prompt, settle_unfinished_turn, whole_turn};
use crate::orchestrator::ephemeral_routing::find_explicit_mention;
use crate::orchestrator::ephemeral_runtime::{
    clear_ephemeral_in_flight, discard_interrupted_ephemeral_turn,
    list_active_ephemeral_turns_state, list_interrupted_ephemeral_turns_state, lock_ephemeral_room,
    mark_ephemeral_in_flight, read_interrupted_ephemeral_turn, InFlightEphemeralTurn,
};
use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::state::AppState;

use super::errors::record_turn_error;
use super::room_turn::{RoomMessage, RoomTurn, USER};
use super::{
    EphemeralTurnFinishedEvent, EphemeralTurnResult, EphemeralUserMessageEvent,
    EPHEMERAL_TURN_FINISHED_EVENT, EPHEMERAL_USER_MESSAGE_EVENT,
};

const RESUME_HISTORY_LIMIT: i64 = 200;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteerEphemeralTurnArgs {
    pub room_id: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteerEphemeralResult {
    pub delivered: bool,
    pub target_agent_id: Option<String>,
    pub target_agent_name: Option<String>,
    pub user_message: Option<EphemeralMessage>,
}

// `shown` é o que o usuário respondeu; `prompt`, quando existe, é o texto que o agente recebe no lugar dele.
pub(crate) struct DecisionReply {
    pub shown: String,
    pub prompt: Option<String>,
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub(crate) async fn resume_ephemeral_from_decision(
    app: AppHandle,
    room_id: String,
    agent_id: String,
    reply: DecisionReply,
) -> Result<EphemeralTurnResult, String> {
    let is_direct = app
        .state::<DbState>()
        .db()
        .and_then(|db| db.read_ephemeral_room(&room_id).ok().flatten())
        .is_some_and(|room| room.is_direct_provider());
    let text = if is_direct {
        reply.shown
    } else {
        format!("@{agent_id} {}", reply.shown)
    };
    let mut message = RoomMessage {
        room_id,
        text,
        prompt: reply.prompt,
        cwd_override: None,
        recorded: false,
    };
    // Serializa por thread: impede que duas respostas de decisão rodem duas instâncias ao mesmo tempo.
    let _room_guard = lock_ephemeral_room(&message.room_id).await;
    // Ninguém espera este retorno e a tela já mostra o envio: sem o evento, ela ficaria em "Enviando…".
    let turn = open_room_turn(&app, &mut message)
        .inspect_err(|error| emit_turn_finished(&app, &message.room_id, None, Some(error.clone()), None))?;
    run_room_turn(&app, turn, message, None).await
}

// Reenvia o que o agente que parou tinha recebido: a mensagem do usuário ou o pedido delegado a ele.
pub(crate) async fn resume_ephemeral_after_fallback(
    app: AppHandle,
    room_id: String,
    agent: Option<Agent>,
    cwd_override: Option<String>,
) -> Result<EphemeralTurnResult, String> {
    let db_state = app.state::<DbState>();
    let db = db_state
        .require()
        .map_err(|error| error.to_string())
        .inspect_err(|error| emit_turn_finished(&app, &room_id, None, Some(error.clone()), None))?;
    let messages = db
        .list_ephemeral_messages(&room_id, 24)
        .map_err(|error| error.to_string())
        .inspect_err(|error| emit_turn_finished(&app, &room_id, None, Some(error.clone()), None))?;
    let name = agent.as_ref().and_then(|agent| {
        let team = app.try_state::<AgentRegistry>()?.team().ok()?;
        Some(team.name_of(agent).to_string())
    });
    let received = |to: &str| {
        agent.as_ref().is_some_and(|agent| to.eq_ignore_ascii_case(agent.as_str()))
            || name.as_deref().is_some_and(|name| to.eq_ignore_ascii_case(name))
    };
    let request = messages
        .iter()
        .rev()
        .find(|message| received(&message.to_agent))
        .or_else(|| messages.iter().rev().find(|message| message.from_agent == USER))
        .map(|message| message.text.clone())
        .unwrap_or_default();
    if request.trim().is_empty() {
        let error = i18n::text(locale_from_app(&app), "ephemeral.emptyMessage").to_string();
        emit_turn_finished(&app, &room_id, None, Some(error.clone()), None);
        return Err(error);
    }
    let (text, prompt) = match &agent {
        Some(agent) => (format!("@{agent} {request}"), Some(request)),
        None => (request, None),
    };
    let mut message = RoomMessage { room_id: room_id.clone(), text, prompt, cwd_override, recorded: true };
    let _room_guard = lock_ephemeral_room(&message.room_id).await;
    let turn = open_room_turn(&app, &mut message)
        .inspect_err(|error| emit_turn_finished(&app, &room_id, None, Some(error.clone()), None))?;
    run_room_turn(&app, turn, message, None).await
}

pub(crate) async fn resume_interrupted_ephemeral_turn(
    app: AppHandle,
    turn: InFlightEphemeralTurn,
    prompt: Option<String>,
) -> Result<EphemeralTurnResult, String> {
    let message = RoomMessage {
        room_id: turn.room_id,
        text: turn.text,
        prompt,
        cwd_override: turn.cwd_override,
        recorded: true,
    };
    execute_ephemeral_turn(&app, message, turn.execution_mode).await
}

#[tauri::command]
pub fn list_active_ephemeral_turns(app: AppHandle) -> Vec<InFlightEphemeralTurn> {
    list_active_ephemeral_turns_state(&app)
}

#[tauri::command]
pub fn list_interrupted_ephemeral_turns(app: AppHandle) -> Vec<InFlightEphemeralTurn> {
    list_interrupted_ephemeral_turns_state(&app)
}

#[tauri::command]
pub async fn resume_ephemeral_turn(
    app: AppHandle,
    room_id: String,
) -> Result<EphemeralTurnResult, String> {
    let (progress, history) = {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        let progress = db.ephemeral_progress(&room_id).map_err(|error| error.to_string())?;
        let history = db
            .list_ephemeral_messages(&room_id, RESUME_HISTORY_LIMIT)
            .map_err(|error| error.to_string())?;
        (progress, history)
    };
    let Some(turn) = read_interrupted_ephemeral_turn(&app, &room_id) else {
        return Err(i18n::format(
            locale_from_app(&app),
            "ephemeral.roomNotFound",
            &[("id", &room_id)],
        ));
    };
    let agent = turn.agent_name.as_deref().or(turn.agent_id.as_deref()).unwrap_or_default();
    let (request, progress) = whole_turn(&history, &turn, progress);
    let prompt = resume_prompt(locale_from_app(&app), agent, &request, &progress);
    resume_interrupted_ephemeral_turn(app, turn, prompt).await
}

#[tauri::command]
pub fn discard_ephemeral_interrupted_turn(app: AppHandle, room_id: String) -> bool {
    discard_interrupted_ephemeral_turn(&app, &room_id)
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

pub fn steer_ephemeral_turn_exec(
    app: &AppHandle,
    args: SteerEphemeralTurnArgs,
) -> Result<SteerEphemeralResult, String> {
    let locale = locale_from_app(app);
    let text = args.text.trim().to_string();
    if text.is_empty() {
        return Err(i18n::text(locale, "ephemeral.emptyMessage").to_string());
    }
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    let room = db
        .read_ephemeral_room(&args.room_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| i18n::format(locale, "ephemeral.roomNotFound", &[("id", &args.room_id)]))?;
    let team = app
        .try_state::<AgentRegistry>()
        .and_then(|registry| registry.team().ok());
    let mentioned = (!room.is_direct_provider())
        .then(|| find_explicit_mention(&text, &room, team.as_ref()))
        .flatten();
    let running = app.state::<AppState>().steering.room_target(&args.room_id, mentioned.as_deref());
    let Some((target, speaker)) = running else {
        return Ok(SteerEphemeralResult {
            delivered: false,
            target_agent_id: mentioned,
            target_agent_name: None,
            user_message: None,
        });
    };
    // Antes de entregar: depois disso o agente já pode responder, e a resposta entraria no trecho antigo.
    publish_recap(app, db, &target.segment);
    if !target.send(i18n::format(locale, "ephemeral.steerPrompt", &[("text", &text)]), &text) {
        return Ok(SteerEphemeralResult {
            delivered: false,
            target_agent_id: Some(speaker.agent_id.clone()),
            target_agent_name: Some(speaker.agent_name.clone()),
            user_message: None,
        });
    }
    let user_message = db
        .append_ephemeral_message(&args.room_id, USER, &speaker.agent_name, &text, None, None)
        .map_err(|error| error.to_string())?;
    let _ = app.emit(
        EPHEMERAL_USER_MESSAGE_EVENT,
        EphemeralUserMessageEvent {
            room_id: args.room_id,
            user_message: user_message.clone(),
        },
    );
    Ok(SteerEphemeralResult {
        delivered: true,
        target_agent_id: Some(speaker.agent_id.clone()),
        target_agent_name: Some(speaker.agent_name.clone()),
        user_message: Some(user_message),
    })
}

#[tauri::command]
pub fn steer_ephemeral_turn(
    app: AppHandle,
    room_id: String,
    text: String,
) -> Result<SteerEphemeralResult, String> {
    steer_ephemeral_turn_exec(&app, SteerEphemeralTurnArgs { room_id, text })
}

pub(super) async fn execute_ephemeral_turn(
    app: &AppHandle,
    mut message: RoomMessage,
    execution_mode: Option<ExecutionMode>,
) -> Result<EphemeralTurnResult, String> {
    let _room_guard = lock_ephemeral_room(&message.room_id).await;
    let turn = open_room_turn(app, &mut message)?;
    run_room_turn(app, turn, message, execution_mode).await
}

fn open_room_turn<'a>(app: &'a AppHandle, message: &mut RoomMessage) -> Result<RoomTurn<'a>, String> {
    message.text = message.text.trim().to_string();
    if message.text.is_empty() {
        return Err(i18n::text(locale_from_app(app), "ephemeral.emptyMessage").to_string());
    }
    let db = app.state::<DbState>().inner().require().map_err(|error| error.to_string())?;
    RoomTurn::open(app, db, message)
}

fn emit_turn_finished(
    app: &AppHandle,
    room_id: &str,
    turn_id: Option<String>,
    error: Option<String>,
    interrupted: Option<InFlightEphemeralTurn>,
) {
    record_turn_error(app, room_id, error.as_deref());
    let _ = app.emit(
        EPHEMERAL_TURN_FINISHED_EVENT,
        EphemeralTurnFinishedEvent { room_id: room_id.to_string(), turn_id, error, interrupted },
    );
}

async fn run_room_turn(
    app: &AppHandle,
    turn: RoomTurn<'_>,
    message: RoomMessage,
    execution_mode: Option<ExecutionMode>,
) -> Result<EphemeralTurnResult, String> {
    let db = turn.db;
    let room_id = message.room_id.clone();

    // O modo escolhido vale só para esta thread; sem escolha, ela segue o do projeto.
    let permissions = &app.state::<AppState>().permissions;
    let origin = ExecutionOrigin::room(turn.project_id(), &room_id);
    if let Some(mode) = execution_mode {
        permissions
            .set_mode(app, origin.clone(), mode)
            .map_err(|error| error.to_string())
            .inspect_err(|error| {
                emit_turn_finished(app, &room_id, Some(turn.turn_id.clone()), Some(error.clone()), None);
            })?;
    }
    mark_ephemeral_in_flight(
        app,
        InFlightEphemeralTurn {
            room_id: room_id.clone(),
            text: message.text.clone(),
            cwd_override: message.cwd_override.clone(),
            execution_mode: Some(permissions.mode(app, &origin)),
            agent_id: Some(turn.member.agent_id.clone()),
            agent_name: Some(turn.member.agent_name.clone()),
            provider_id: (!turn.member.profile.cli.is_empty()).then(|| turn.member.profile.cli.clone()),
            model: (!turn.member.profile.model.is_empty()).then(|| turn.member.profile.model.clone()),
            started_at: now_millis(),
        },
    );
    // O erro anterior não pode reaparecer se o app fechar no meio deste turno.
    record_turn_error(app, &room_id, None);
    let stop = turn.stop.clone();
    let turn_id = turn.turn_id.clone();
    let mut result = turn.run(&message).await;
    let mut interrupted = None;
    if matches!(&result, Ok(done) if done.error.is_none()) {
        clear_ephemeral_in_flight(app, &room_id);
    } else {
        let settled = settle_unfinished_turn(app, db, &room_id, stop.is_stopped());
        interrupted = settled.interrupted;
        if let Ok(done) = &mut result {
            done.room_title = settled.title.or(done.room_title.take());
            if interrupted.is_some() {
                done.error = None;
            }
        }
    }
    let finished_error = match &result {
        Ok(res) => res.error.clone(),
        Err(err) => Some(err.clone()),
    };
    emit_turn_finished(app, &room_id, Some(turn_id), finished_error, interrupted);
    result
}
