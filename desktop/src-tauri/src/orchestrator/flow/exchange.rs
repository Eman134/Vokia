use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentError, AgentProfile, Team};
use crate::claude::ProjectAccess;
use crate::db::OrchestrationSnapshot;
use crate::events::{AgentState, Speaker};
use crate::orchestration::policy::placed_participants;
use crate::permissions::ExecutionOrigin;
use crate::roles::RoleRegistry;
use crate::session_key::SessionKey;
use crate::state::AppState;
use crate::task::{
    fast_definition, long_request_text, needs_llm_interpreter, parse_definition, ActiveTask, TaskDefinition,
    TaskKind, TaskOutcome, CONVERSATION_VAR,
};

use super::super::archive::archive_task;
use super::super::emit::{emit_error_message, emit_state, report_limits, set_agent_channel, MessageScope};
use super::super::error::FlowError;
use super::super::fallback::ask_with_fallback;
use super::super::project_context::{
    load_project, project_context, project_context_without_tree, project_dir_of, scan_structure,
};
use super::super::prompts::{interpreter_role, no_names};
use super::super::runs::auto_pause_on_limit;
use super::super::session_pool::ExchangeSessions;
use super::super::turns::{first_speaker, run_turns, with_cache, Exchange, ExchangeOutcome, USER_LABEL};
use super::channel::{find_channel, with_channel_note};
use super::lifecycle::load_orchestration;
use super::workspace::{attachments_dir, working_dir};

// Limite de uso e falha do CLI aparecem na conversa; os demais erros sobem para o alerta geral.
pub(super) fn report_step_error(app: &AppHandle, project_id: i64, agent: &Agent, scope: MessageScope<'_>, error: &FlowError) {
    if error.is_limit() || error.is_cli_failure() {
        let _ = emit_error_message(app, project_id, Speaker::from(agent.clone()), scope, &error.user_message_in(crate::i18n::locale_from_app(app)));
    }
}

pub(super) struct ExchangeRequest<'a> {
    pub(super) request: &'a str,
    pub(super) item_id: Option<&'a str>,
    pub(super) channel_id: Option<i64>,
    pub(super) run_id: Option<u64>,
    pub(super) reply_to: Option<&'a Agent>,
    pub(super) awaits_return: bool,
    pub(super) user_authored: bool,
}

// As sessões do projeto ficam reservadas até o fim da mensagem; a ordem fixa evita impasse entre fluxos.
pub(super) async fn run_exchange(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    team: &Team,
    request: ExchangeRequest<'_>,
) -> Result<ExchangeOutcome, FlowError> {
    // Lock por instância + card: réplicas, agentes ou cards distintos rodam em paralelo no mesmo projeto.
    let thread_key = format!("agent:{}:{}", key.agent, request.item_id.unwrap_or(""));
    let task = state.sessions.task_lock(key.project_id, &thread_key);
    let _task_guard = task.lock_owned().await;
    let mut sessions = ExchangeSessions::new(&state.sessions, key.project_id);
    let result = exchange_turns(app, state, key, &mut sessions, team, request).await;
    sessions.release().await;
    result
}

async fn exchange_turns(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    sessions: &mut ExchangeSessions<'_>,
    team: &Team,
    request: ExchangeRequest<'_>,
) -> Result<ExchangeOutcome, FlowError> {
    let ExchangeRequest {
        request: raw_request,
        item_id,
        channel_id,
        run_id,
        reply_to,
        awaits_return,
        user_authored,
    } = request;
    set_agent_channel(app, key.project_id, &key.agent, item_id, channel_id);
    emit_state(app, key.project_id, key.agent.clone(), AgentState::Sending, item_id)?;
    let channel = find_channel(app, key.project_id, channel_id, team);
    let channel_id = channel.as_ref().map(|found| found.id);
    let request = with_channel_note(raw_request, channel.as_ref());
    let request = request.as_str();
    let project = load_project(app, key.project_id)?;
    let project_dir = project_dir_of(&project)?;
    let attachments_dir = attachments_dir(app, key.project_id)?;
    // Snapshot único da troca: edições feitas durante ela só valem na próxima.
    let orchestration = load_orchestration(app)?;
    let working = working_dir(app, state, key.project_id, item_id, channel_id, orchestration.as_ref(), &project_dir, false, None).await?;
    let mut definition = interpret_task(app, state, request, key.clone(), team, orchestration.as_ref())
        .await
        .inspect_err(|error| report_step_error(app, key.project_id, &key.agent, MessageScope { channel_id, item_id }, error))?;
    definition.participants = placed_participants(
        orchestration.as_ref(),
        std::mem::take(&mut definition.participants),
        &key.agent,
    );
    // Conversa do usuário na thread do card não conclui a etapa dele; vira trabalho se o agente de fato fizer algo.
    let chatting = user_authored && definition.kind == TaskKind::Conversa;
    if definition.has_task_structure() || (item_id.is_some() && !chatting) {
        definition.promote_to_demand();
    } else if item_id.is_none() && reply_to.is_some() {
        // O texto do repasse descreve a tarefa com verbos de trabalho mesmo quando ela é só uma pergunta.
        definition.kind = TaskKind::Conversa;
    }
    // Ember só orquestra: sem agente técnico na troca, nem lê a pasta. Sem cache: ela é relida a cada exchange.
    let ember_only = key.agent == Agent::ember()
        && definition.participants.iter().all(|participant| *participant == key.agent);
    let context = if ember_only {
        project_context_without_tree(&project)
    } else {
        let tree = scan_structure(&project_dir).await;
        project_context(&project, tree.as_ref(), crate::i18n::locale_from_app(app))
    };
    if first_speaker(&definition, &key.agent) != key.agent {
        emit_state(app, key.project_id, key.agent.clone(), AgentState::Idle, item_id)?;
    }
    begin_task(app, state, key.project_id, &definition, request)?;
    let origin = ExecutionOrigin { item_id: item_id.map(str::to_string), channel_id, ..ExecutionOrigin::project(key.project_id) };
    let mode = state.permissions.mode(app, &origin);
    let mut transcript = vec![format!("{USER_LABEL}: {request}")];
    let exchange = Exchange {
        app,
        state,
        project: ProjectAccess {
            dir: &working,
            attachments: &attachments_dir,
            extra_dirs: &[],
            mode,
            builtin_tools: true,
        },
        project_context: &context,
        request,
        original_request: raw_request,
        user_request: user_authored.then_some(raw_request),
        item_id,
        channel_id,
        key: key.clone(),
        definition: &definition,
        team,
        orchestration: orchestration.as_ref(),
        run_id,
        reply_to,
        awaits_return,
    };
    let result = run_turns(&exchange, sessions, &mut transcript).await;
    let outcome = match &result {
        Ok(exchange_outcome) => exchange_outcome.outcome,
        Err(error) if error.is_limit() && auto_pause_on_limit(app) => TaskOutcome::Paused,
        Err(_) => TaskOutcome::Failed,
    };
    let closed = close_task(state, key.project_id, outcome, transcript);
    let exchange_outcome = result?;
    closed?;
    Ok(exchange_outcome)
}

async fn interpret_task(
    app: &AppHandle,
    state: &AppState,
    request: &str,
    key: SessionKey,
    team: &Team,
    orchestration: Option<&OrchestrationSnapshot>,
) -> Result<TaskDefinition, FlowError> {
    let origin = key.agent;
    let (variable_names, has_running_task) = with_cache(state, key.project_id, |cache| {
        let names: Vec<String> = cache
            .names()
            .into_iter()
            .filter(|name| name != CONVERSATION_VAR)
            .collect();
        Ok((names, cache.has_running_task()))
    })?;
    // Pedido comum não gasta uma chamada ao modelo só para virar definição: o interpretador fica para revezamento e variáveis.
    if !needs_llm_interpreter(request, !variable_names.is_empty()) {
        return Ok(fast_definition(&origin, request, team, !has_running_task));
    }
    let profile = profile_of(team, &origin)?;
    let locale = crate::i18n::locale_from_app(app);
    let names = if variable_names.is_empty() {
        no_names(locale).to_string()
    } else {
        variable_names.join(", ")
    };
    let message = format!(
        "{} Recipient: {}. Existing variables: {names}. Request: {request}",
        team.roster_line(),
        team.name_of(&origin)
    );
    let registered_role = app
        .state::<RoleRegistry>()
        .of_profile(profile)
        .map_err(FlowError::Roles)?;
    let role = interpreter_role(team, orchestration, registered_role.as_ref(), locale);
    let reply = ask_with_fallback(app, state, &origin, profile, &message, &role).await?;
    report_limits(app, reply.limits)?;
    Ok(parse_definition(&reply.text, &origin, request, team))
}

pub(in crate::orchestrator) fn profile_of<'a>(team: &'a Team, agent: &Agent) -> Result<&'a AgentProfile, FlowError> {
    team.profile(agent)
        .ok_or_else(|| FlowError::Team(AgentError::UnknownAgent(agent.to_string())))
}

fn begin_task(
    app: &AppHandle,
    state: &AppState,
    project_id: i64,
    definition: &TaskDefinition,
    request: &str,
) -> Result<(), FlowError> {
    let archived = with_cache(state, project_id, |cache| {
        let archived = if definition.nova_tarefa { cache.archive() } else { None };
        let task = ActiveTask {
            objetivo: definition.objetivo.clone(),
            participants: definition.participants.clone(),
            long_request: long_request_text(request),
            outcome: None,
        };
        cache.start_task(task, definition.variables.clone())?;
        Ok(archived)
    })?;
    match archived {
        Some(record) => archive_task(app, state, record),
        None => Ok(()),
    }
}

fn close_task(
    state: &AppState,
    project_id: i64,
    outcome: TaskOutcome,
    transcript: Vec<String>,
) -> Result<(), FlowError> {
    with_cache(state, project_id, |cache| {
        cache.finish_task(outcome);
        cache.push_conversation(transcript);
        Ok(())
    })
}
