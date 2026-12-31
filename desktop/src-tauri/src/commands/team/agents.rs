use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentError, AgentRegistry};
use crate::claude;
use crate::console_log::ConsoleEntry;
use crate::db::{AgentPause, DbState};
use crate::orchestrator;
use crate::session_key::SessionKey;
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentConsoleArgs {
    pub project_id: i64,
    pub agent: Agent,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetAgentPausedArgs {
    pub project_id: i64,
    pub agent: Agent,
    pub paused: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StopAgentTurnArgs {
    pub project_id: i64,
    pub agent: Agent,
    pub item_id: Option<String>,
    #[serde(default)]
    pub channel_id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestTargetArgs {
    pub project_id: i64,
    pub to: Agent,
    #[serde(default)]
    pub item_id: Option<String>,
    #[serde(default)]
    pub channel_id: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestTarget {
    pub agent: Agent,
    pub busy: bool,
}

pub(crate) async fn check_connection_exec() -> bool {
    claude::is_reachable().await
}

pub(crate) fn agent_console_exec(app: &AppHandle, args: AgentConsoleArgs) -> Vec<ConsoleEntry> {
    app.state::<AppState>().console.snapshot(&SessionKey {
        project_id: args.project_id,
        agent: args.agent,
    })
}

pub(crate) fn list_agent_pauses_exec(app: &AppHandle) -> Result<Vec<AgentPause>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.agent_pauses().map_err(|error| error.to_string())
}

pub(crate) fn set_agent_paused_exec(
    app: &AppHandle,
    args: SetAgentPausedArgs,
) -> Result<(), String> {
    ensure_agent_exists(&app.state::<AgentRegistry>(), &args.agent)?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let agent = args.agent;
    db.set_agent_paused(args.project_id, agent.clone(), args.paused)
        .map_err(|error| error.to_string())?;
    orchestrator::emit_agent_pauses_changed(app).map_err(|error| error.to_string())?;
    if args.paused {
        app.state::<AppState>()
            .continuations
            .cancel_agent(args.project_id, &agent);
    } else {
        orchestrator::release_held(app, &app.state::<AppState>(), args.project_id);
    }
    Ok(())
}

pub(crate) async fn stop_agent_turn_exec(
    app: &AppHandle,
    args: StopAgentTurnArgs,
) -> Result<bool, String> {
    ensure_agent_exists(&app.state::<AgentRegistry>(), &args.agent)?;
    orchestrator::stop_agent_turn(
        app,
        &app.state::<AppState>(),
        args.project_id,
        &args.agent,
        args.item_id.as_deref(),
        args.channel_id,
    )
    .await
    .map_err(|error| error.to_string())
}

pub(crate) fn request_target_exec(
    app: &AppHandle,
    args: RequestTargetArgs,
) -> Result<RequestTarget, String> {
    ensure_agent_exists(&app.state::<AgentRegistry>(), &args.to)?;
    let state = app.state::<AppState>();
    let (agent, busy) = orchestrator::request_target(
        app,
        &state,
        args.project_id,
        &args.to,
        args.item_id.as_deref(),
        args.channel_id,
    )
    .map_err(|error| error.to_string())?;
    Ok(RequestTarget { agent, busy })
}

pub(crate) fn ensure_agent_exists(registry: &AgentRegistry, agent: &Agent) -> Result<(), String> {
    let team = registry.team().map_err(|error| error.to_string())?;
    if team.profile(agent).is_none() {
        return Err(AgentError::UnknownAgent(agent.to_string()).to_string());
    }
    Ok(())
}

#[tauri::command]
pub async fn check_connection() -> bool {
    check_connection_exec().await
}

#[tauri::command]
pub fn agent_console(app: AppHandle, project_id: i64, agent: Agent) -> Vec<ConsoleEntry> {
    agent_console_exec(&app, AgentConsoleArgs { project_id, agent })
}

#[tauri::command]
pub fn list_agent_pauses(app: AppHandle) -> Result<Vec<AgentPause>, String> {
    list_agent_pauses_exec(&app)
}

#[tauri::command]
pub fn set_agent_paused(
    app: AppHandle,
    project_id: i64,
    agent: Agent,
    paused: bool,
) -> Result<(), String> {
    set_agent_paused_exec(
        &app,
        SetAgentPausedArgs {
            project_id,
            agent,
            paused,
        },
    )
}

#[tauri::command]
pub async fn stop_agent_turn(
    app: AppHandle,
    project_id: i64,
    agent: Agent,
    item_id: Option<String>,
    channel_id: Option<i64>,
) -> Result<bool, String> {
    stop_agent_turn_exec(
        &app,
        StopAgentTurnArgs {
            project_id,
            agent,
            item_id,
            channel_id,
        },
    )
    .await
}

#[tauri::command]
pub fn request_target(app: AppHandle, args: RequestTargetArgs) -> Result<RequestTarget, String> {
    request_target_exec(&app, args)
}
