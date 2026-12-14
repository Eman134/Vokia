use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentError, AgentRegistry};
use crate::attachments;
use crate::claude::{self, CliProblem};
use crate::console_log::ConsoleEntry;
use crate::db::{AgentPause, DbState, InterruptedRun, QueuedRequestRecord};
use crate::events::Speaker;
use crate::i18n::{self, locale_from_app, Locale};
use crate::orchestrator::{self, RequestOutcome};
use crate::permissions::{Answer, PermissionError};
use crate::session_key::SessionKey;
use crate::state::{AppState, RequestContext};

const PERMISSION_REASON_MAX_CHARS: usize = 500;
const BTW_COMMAND: &str = "/btw";
const BTW_MEMORY_BUDGET: usize = 1400;
const BTW_CONTEXT_MESSAGES: usize = 6;
const BTW_SNIPPET_CHARS: usize = 180;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentConsoleArgs {
    pub project_id: i64,
    pub agent: Agent,
}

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
}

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
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DismissDecisionArgs {
    pub id: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InterruptedRunArgs {
    pub id: i64,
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
pub(crate) struct EnqueueQueuedRequestArgs {
    pub project_id: i64,
    pub to: Agent,
    pub text: String,
    pub channel_id: Option<i64>,
    pub item_id: Option<String>,
    pub attachments: Option<Vec<String>>,
    #[serde(default)]
    pub user_authored: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateQueuedRequestArgs {
    pub id: i64,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoveQueuedRequestArgs {
    pub id: i64,
    pub direction: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemoveQueuedRequestArgs {
    pub id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AskBtwArgs {
    #[serde(default)]
    pub project_id: Option<i64>,
    #[serde(default)]
    pub agent: Option<Agent>,
    #[serde(default)]
    pub item_id: Option<String>,
    pub question: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AskBtwResponse {
    pub agent: Agent,
    pub answer: String,
}

pub(crate) fn cli_problem_exec(app: &AppHandle) -> Option<CliProblem> {
    app.state::<AppState>().cli().err()
}

pub(crate) async fn recheck_cli_exec(app: &AppHandle) -> Option<CliProblem> {
    let state = app.state::<AppState>();
    let located = claude::locate().await;
    let problem = located.as_ref().err().cloned();
    state.set_cli(located);
    problem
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

pub(crate) async fn send_request_exec(
    app: &AppHandle,
    args: SendRequestArgs,
) -> Result<RequestOutcome, String> {
    let state = app.state::<AppState>();
    ensure_agent_exists(&app.state::<AgentRegistry>(), &args.to)?;
    let attachment_ids = args.attachments.unwrap_or_default();
    let mut text = if attachment_ids.is_empty() {
        args.text
    } else {
        let db = app.state::<DbState>();
        let db = db.require().map_err(|error| error.to_string())?;
        let taken = attachments::find_for_send(db, args.project_id, &attachment_ids)
            .map_err(|error| error.to_string())?;
        attachments::append_block(&args.text, &taken)
    };
    text = append_referenced_messages(app, args.project_id, text);
    let mut context = RequestContext::new(args.run_id, args.item_id, args.channel_id);
    context.attachments = attachment_ids;
    context.steer = args.steer;
    context.user_authored = args.user_authored;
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
    orchestrator::answer_decision(app, &app.state::<AppState>(), args.id, &args.answer)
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

pub(crate) fn list_agent_pauses_exec(app: &AppHandle) -> Result<Vec<AgentPause>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.agent_pauses().map_err(|error| error.to_string())
}

pub(crate) fn list_interrupted_runs_exec(app: &AppHandle) -> Result<Vec<InterruptedRun>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.interrupted_runs().map_err(|error| error.to_string())
}

pub(crate) async fn resume_interrupted_run_exec(
    app: &AppHandle,
    args: InterruptedRunArgs,
) -> Result<RequestOutcome, String> {
    orchestrator::resume_run(app, &app.state::<AppState>(), args.id)
        .await
        .map_err(|error| error.to_string())
}

pub(crate) fn discard_interrupted_run_exec(
    app: &AppHandle,
    args: InterruptedRunArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.discard_interrupted_run(args.id)
        .map_err(|error| error.to_string())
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
        orchestrator::drain_waiting_for_project(app, &app.state::<AppState>(), args.project_id);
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestTargetArgs {
    pub project_id: i64,
    pub to: Agent,
    #[serde(default)]
    pub item_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestTarget {
    pub agent: Agent,
    pub busy: bool,
}

pub(crate) fn request_target_exec(app: &AppHandle, args: RequestTargetArgs) -> Result<RequestTarget, String> {
    ensure_agent_exists(&app.state::<AgentRegistry>(), &args.to)?;
    let state = app.state::<AppState>();
    let (agent, busy) = orchestrator::request_target(app, &state, args.project_id, &args.to, args.item_id.as_deref())
        .map_err(|error| error.to_string())?;
    Ok(RequestTarget { agent, busy })
}

pub(crate) fn list_queued_requests_exec(app: &AppHandle) -> Result<Vec<QueuedRequestRecord>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_queued_requests().map_err(|error| error.to_string())
}

pub(crate) fn enqueue_queued_request_exec(
    app: &AppHandle,
    args: EnqueueQueuedRequestArgs,
) -> Result<QueuedRequestRecord, String> {
    if args.to == Agent::ember() {
        return Err(crate::i18n::tr(
            crate::i18n::locale_from_app(app),
            "O Ember não possui fila; envie o pedido diretamente para ele delegar.",
            "Ember does not have a queue; send the request directly for delegation.",
        )
        .to_string());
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
    )
    .map_err(|error| error.to_string())
}

pub(crate) fn update_queued_request_exec(
    app: &AppHandle,
    args: UpdateQueuedRequestArgs,
) -> Result<bool, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.update_queued_request(args.id, &args.text)
        .map_err(|error| error.to_string())
}

pub(crate) fn move_queued_request_exec(
    app: &AppHandle,
    args: MoveQueuedRequestArgs,
) -> Result<bool, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.move_queued_request(args.id, &args.direction)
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
pub fn cli_problem(app: AppHandle) -> Option<CliProblem> {
    cli_problem_exec(&app)
}

#[tauri::command]
pub async fn recheck_cli(app: AppHandle) -> Option<CliProblem> {
    recheck_cli_exec(&app).await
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
        },
    )
    .await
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
pub async fn answer_decision(app: AppHandle, id: u64, answer: String) -> Result<(), String> {
    answer_decision_exec(&app, AnswerDecisionArgs { id, answer }).await
}

#[tauri::command]
pub fn dismiss_decision(app: AppHandle, id: u64) -> Result<(), String> {
    dismiss_decision_exec(&app, DismissDecisionArgs { id })
}

#[tauri::command]
pub fn list_agent_pauses(app: AppHandle) -> Result<Vec<AgentPause>, String> {
    list_agent_pauses_exec(&app)
}

#[tauri::command]
pub fn list_interrupted_runs(app: AppHandle) -> Result<Vec<InterruptedRun>, String> {
    list_interrupted_runs_exec(&app)
}

#[tauri::command]
pub async fn resume_interrupted_run(app: AppHandle, id: i64) -> Result<RequestOutcome, String> {
    resume_interrupted_run_exec(&app, InterruptedRunArgs { id }).await
}

#[tauri::command]
pub fn discard_interrupted_run(app: AppHandle, id: i64) -> Result<(), String> {
    discard_interrupted_run_exec(&app, InterruptedRunArgs { id })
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

#[tauri::command]
pub fn list_queued_requests(app: AppHandle) -> Result<Vec<QueuedRequestRecord>, String> {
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
        },
    )
}

#[tauri::command]
pub fn update_queued_request(app: AppHandle, id: i64, text: String) -> Result<bool, String> {
    update_queued_request_exec(&app, UpdateQueuedRequestArgs { id, text })
}

#[tauri::command]
pub fn move_queued_request(app: AppHandle, id: i64, direction: String) -> Result<bool, String> {
    move_queued_request_exec(&app, MoveQueuedRequestArgs { id, direction })
}

#[tauri::command]
pub fn remove_queued_request(app: AppHandle, id: i64) -> Result<bool, String> {
    remove_queued_request_exec(&app, RemoveQueuedRequestArgs { id })
}

pub(crate) async fn ask_btw_exec(
    app: &AppHandle,
    args: AskBtwArgs,
) -> Result<AskBtwResponse, String> {
    let locale = locale_from_app(app);
    let question = args.question.trim();
    if question.is_empty() {
        return Err(i18n::text(locale, "btw.emptyQuestion").to_string());
    }
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|error| error.to_string())?;
    let target_agent = args.agent.unwrap_or_else(Agent::ember);
    let profile = team
        .profile(&target_agent)
        .or_else(|| team.profiles().iter().next())
        .cloned()
        .ok_or_else(|| i18n::text(locale, "btw.noAgent").to_string())?;
    let state = app.state::<AppState>();
    let default_cli = state.cli().map_err(|problem| problem.reason)?;

    let item_id = args.item_id.as_deref().filter(|id| !id.trim().is_empty());
    let context_block = args
        .project_id
        .map(|pid| btw_context(app, locale, pid, item_id, profile.id.as_str()))
        .unwrap_or_default();

    let role = i18n::format(
        locale,
        "btw.role",
        &[("name", profile.name.as_str()), ("role", profile.role.as_str())],
    );
    let prompt = if context_block.is_empty() {
        question.to_string()
    } else {
        format!(
            "{context_block}\n\n{}\n{question}",
            i18n::text(locale, "btw.question")
        )
    };
    let reply = orchestrator::fallback::ask_with_fallback(
        app,
        &state,
        &default_cli,
        &profile.id,
        &profile,
        &prompt,
        &role,
    )
    .await
    .map_err(|error| error.to_string())?;
    let answer = reply.text.trim().to_string();

    if let (Some(pid), Some(item)) = (args.project_id, item_id) {
        record_btw_in_thread(app, pid, item, &profile.id, question, &answer)?;
    }

    Ok(AskBtwResponse {
        agent: profile.id,
        answer,
    })
}

pub(crate) fn btw_context(
    app: &AppHandle,
    locale: Locale,
    project_id: i64,
    item_id: Option<&str>,
    agent_id: &str,
) -> String {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return String::new();
    };
    let memory = crate::commands::learning::build_compact_memory_context(
        db,
        project_id,
        None,
        Some(agent_id),
        BTW_MEMORY_BUDGET,
    );
    let (heading, messages) = match item_id {
        Some(item) => (
            "btw.taskConversation",
            db.list_item_messages(project_id, item, BTW_CONTEXT_MESSAGES),
        ),
        None => (
            "btw.recentConversation",
            db.list_messages_for_review(project_id, 0, BTW_CONTEXT_MESSAGES),
        ),
    };
    let conversation = messages
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let snippet: String = m
                .text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(BTW_SNIPPET_CHARS)
                .collect();
            format!("- {} -> {}: {snippet}", m.from_agent, m.to_agent)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut parts = Vec::new();
    if !memory.is_empty() {
        parts.push(memory);
    }
    if !conversation.is_empty() {
        parts.push(format!("{}\n{conversation}", i18n::text(locale, heading)));
    }
    parts.join("\n\n")
}

// A pergunta entra com o prefixo /btw para se distinguir do pedido normal na thread; nada aqui aciona o fluxo de orquestração.
fn record_btw_in_thread(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    agent: &Agent,
    question: &str,
    answer: &str,
) -> Result<(), String> {
    let scope = || orchestrator::MessageScope {
        channel_id: None,
        item_id: Some(item_id),
    };
    orchestrator::emit_message(
        app,
        project_id,
        Speaker::User,
        Speaker::from(agent.clone()),
        &format!("{BTW_COMMAND} {question}"),
        scope(),
        None,
        None,
        None,
    )
    .map_err(|error| error.to_string())?;
    if answer.is_empty() {
        return Ok(());
    }
    orchestrator::emit_message(
        app,
        project_id,
        Speaker::from(agent.clone()),
        Speaker::User,
        answer,
        scope(),
        None,
        None,
        None,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn ask_btw(
    app: AppHandle,
    project_id: Option<i64>,
    agent: Option<Agent>,
    item_id: Option<String>,
    question: String,
) -> Result<AskBtwResponse, String> {
    ask_btw_exec(
        &app,
        AskBtwArgs {
            project_id,
            agent,
            item_id,
            question,
        },
    )
    .await
}

pub(crate) fn ensure_agent_exists(registry: &AgentRegistry, agent: &Agent) -> Result<(), String> {
    let team = registry.team().map_err(|error| error.to_string())?;
    if team.profile(agent).is_none() {
        return Err(AgentError::UnknownAgent(agent.to_string()).to_string());
    }
    Ok(())
}

pub(crate) fn parse_message_ref(token: &str) -> Option<(i64, Option<i64>)> {
    let trimmed = token.trim().trim_start_matches('#');
    let rest = trimmed.strip_prefix("msg-")?;
    if let Some((time_str, id_str)) = rest.split_once('-') {
        let time = time_str.parse::<i64>().ok()?;
        let id = id_str.parse::<i64>().ok()?;
        Some((time, Some(id)))
    } else {
        let time = rest.parse::<i64>().ok()?;
        Some((time, None))
    }
}

fn extract_message_refs(text: &str) -> Vec<(String, i64, Option<i64>)> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find("msg-") {
        let after_prefix = &rest[pos + 4..];
        let digits_len = after_prefix
            .bytes()
            .take_while(|b| b.is_ascii_digit() || *b == b'-')
            .count();
        let candidate = &rest[pos..pos + 4 + digits_len];
        let trimmed = candidate.trim_end_matches('-');
        if let Some((time, id)) = parse_message_ref(trimmed) {
            if !found.iter().any(|(raw, _, _)| raw == trimmed) {
                found.push((trimmed.to_string(), time, id));
                if found.len() >= 5 {
                    break;
                }
            }
        }
        rest = &rest[pos + 4 + digits_len.max(1)..];
    }
    found
}

fn append_referenced_messages(app: &AppHandle, project_id: i64, text: String) -> String {
    let refs = extract_message_refs(&text);
    if refs.is_empty() {
        return text;
    }
    let state = app.state::<DbState>();
    let Ok(db) = state.require() else {
        return text;
    };
    let mut blocks = Vec::new();
    for (label, time, id) in refs {
        if let Ok(Some(msg)) = db.find_message_by_ref(project_id, time, id) {
            let preview: String = msg.text.chars().take(1200).collect();
            blocks.push(format!(
                "[Mensagem referenciada {label} · de: {} · para: {} · time: {}]\n{}",
                msg.from, msg.to, msg.time, preview
            ));
        }
    }
    if blocks.is_empty() {
        return text;
    }
    format!("{text}\n\n{}", blocks.join("\n\n"))
}

#[cfg(test)]
mod message_ref_tests {
    use super::*;

    #[test]
    fn extract_message_refs_parses_timestamp_and_id() {
        let refs = extract_message_refs("Veja msg-1734130000000-42 e também #msg-1734130000999.");
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0], ("msg-1734130000000-42".to_string(), 1734130000000, Some(42)));
        assert_eq!(refs[1], ("msg-1734130000999".to_string(), 1734130000999, None));
    }
}
