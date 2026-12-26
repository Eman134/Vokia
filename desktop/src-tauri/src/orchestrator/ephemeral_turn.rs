use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex as StdMutex;
use std::time::Instant;

use tauri::{AppHandle, Emitter, Manager};

use crate::agents::Agent;
use crate::claude::{kill_process_tree, Access, ClaudeError, ProjectAccess, Reply, TurnActivity, TurnUsage};
use crate::commands::ephemeral::{EphemeralTurnAgentEvent, EPHEMERAL_TURN_AGENT_EVENT};
use crate::db::OrchestrationSnapshot;
use crate::i18n::{locale_from_app, Locale};
use crate::mcp::Delegation;
use crate::permissions::{ExecutionMode, ExecutionOrigin, PermissionGate, PermissionLevel};
use crate::providers::ProviderRegistry;
use crate::session_key::SessionKey;
use crate::state::AppState;
use crate::usage::UsageLimitGate;

use super::adapters::ProviderAdapter;
use super::agent_session::{
    decode_provider_session, encode_provider_session, grants_per_session, has_builtin_tools, interrupted_error,
    offers_shell, tool_mode_for, AgentCall, Failover, McpLaunch, ProjectShell, SESSION_CLOSE_GRACE,
};
use super::console::ConsoleSink;
use super::economy::ModelPolicy;
use super::emit::report_limits;
use super::ephemeral_decision::{publish_ephemeral_decision, split_marked_decision};
use super::ephemeral_llm::{record_thread_usage, thread_model};
use super::ephemeral_role::RoomRole;
use super::ephemeral_routing::ResolvedMember;
use super::ephemeral_runtime::{room_dir, EphemeralRuntime, RoomStop};
use super::error::FlowError;
use super::fallback::{
    load_global_active_llm, load_global_fallback, no_provider_error, resolve_candidates_with, ResolvedCandidate,
};
use super::flow::load_orchestration;
use super::plan_approval::mode_notes;
use super::project_context::{load_project, project_context_without_tree};
use super::session_pool::NO_PID;

const ATTACHMENTS_FOLDER: &str = "attachments";

pub(crate) struct EphemeralTurnRequest {
    pub room_id: String,
    pub project_id: Option<i64>,
    pub member: ResolvedMember,
    pub cwd: PathBuf,
    pub prompt: String,
    // Mensagem com o histórico da thread, usada quando não há sessão a retomar no provedor que vai responder.
    pub opening_prompt: Option<String>,
    pub user_text: String,
    pub room_instructions: String,
    pub flow_context: Option<String>,
    pub roster_summary: Option<String>,
    // Só quem fala sozinho na thread aparece como agente da vez; ramos paralelos não disputam o lugar.
    pub announces: bool,
    pub stop: RoomStop,
}

pub(crate) struct EphemeralTurnOutput {
    pub text: String,
    pub activity: Option<TurnActivity>,
    pub usage: Option<TurnUsage>,
    pub delegations: Vec<Delegation>,
    pub provider_id: String,
}

pub(crate) async fn run_ephemeral_turn(
    app: &AppHandle,
    request: EphemeralTurnRequest,
) -> Result<EphemeralTurnOutput, String> {
    let locale = locale_from_app(app);
    run_member(app, locale, &request)
        .await
        .map_err(|error| error.user_message_in(locale))
}

pub(crate) fn interrupted_message(app: &AppHandle) -> String {
    interrupted_error(app).user_message_in(locale_from_app(app))
}

async fn run_member(
    app: &AppHandle,
    locale: Locale,
    request: &EphemeralTurnRequest,
) -> Result<EphemeralTurnOutput, FlowError> {
    if request.stop.is_stopped() {
        return Err(interrupted_error(app));
    }
    let state = app.state::<AppState>();
    let agent = Agent::from_stored(&request.member.agent_id).unwrap_or_else(Agent::ember);
    let runner = MemberRunner::prepare(app, &state, locale, request, &agent)?;
    let global_active = load_global_active_llm(app);
    let providers = app.state::<ProviderRegistry>();
    let mut profile = request.member.profile.clone();
    if let Some(provider) = providers.get(&profile.cli).ok().filter(|_| !profile.follow_default_llm && profile.model_tier.is_none()) {
        profile.model = thread_model(&provider, Some(&profile.model), global_active.as_ref());
    }
    let candidates = resolve_candidates_with(
        &agent,
        &profile,
        &providers,
        &state,
        global_active.as_ref(),
        &load_global_fallback(app),
        Some(runner.level),
        &ModelPolicy { agent: Some(agent.clone()), route: None },
    );
    runner.console.started();
    let mut failover = Failover::new(app, &state, &agent, &profile, global_active.as_ref());
    let result = runner.first_reply(&candidates, &mut failover).await;
    runner.console.finished(&result);
    result
}

// Contexto fixo do turno de um agente na thread; cada provedor da lista é tentado com ele até um responder.
struct MemberRunner<'a> {
    app: &'a AppHandle,
    state: &'a AppState,
    locale: Locale,
    request: &'a EphemeralTurnRequest,
    agent: &'a Agent,
    origin: ExecutionOrigin,
    level: PermissionLevel,
    project_context: Option<String>,
    orchestration: Option<OrchestrationSnapshot>,
    attachments: PathBuf,
    grant_per_session: bool,
    granted: StdMutex<HashSet<String>>,
    console: ConsoleSink<'a>,
}

impl<'a> MemberRunner<'a> {
    fn prepare(
        app: &'a AppHandle,
        state: &'a AppState,
        locale: Locale,
        request: &'a EphemeralTurnRequest,
        agent: &'a Agent,
    ) -> Result<Self, FlowError> {
        let project_id = request.project_id.unwrap_or_default();
        let project = request.project_id.map(|id| load_project(app, id)).transpose()?;
        let origin = ExecutionOrigin::room(project_id, &request.room_id);
        let by_mode = level_of(state.permissions.mode(app, &origin));
        let level = project
            .as_ref()
            .map_or(by_mode, |project| by_mode.most_restrictive(project.permission_level));
        let attachments = room_dir(app, &request.room_id).join(ATTACHMENTS_FOLDER);
        for dir in [&request.cwd, &attachments] {
            std::fs::create_dir_all(dir).map_err(|error| FlowError::ProjectFolder(error.to_string()))?;
        }
        Ok(Self {
            app,
            state,
            locale,
            request,
            agent,
            origin,
            level,
            project_context: project.as_ref().map(project_context_without_tree),
            orchestration: load_orchestration(app)?,
            attachments,
            grant_per_session: grants_per_session(app)?,
            granted: StdMutex::default(),
            console: ConsoleSink::for_ephemeral(
                app,
                SessionKey { project_id, agent: agent.clone() },
                request.room_id.clone(),
            ),
        })
    }

    async fn first_reply(
        &self,
        candidates: &[ResolvedCandidate],
        failover: &mut Failover<'_>,
    ) -> Result<EphemeralTurnOutput, FlowError> {
        for (idx, candidate) in candidates.iter().enumerate() {
            self.console.reset_acted();
            self.announce(candidate);
            let mut call = self.build_call(candidate)?;
            let started = Instant::now();
            match self.ask(&mut call).await {
                Ok(mut reply) => {
                    failover.register_override(candidate);
                    if let Some(usage) = reply.usage.as_mut() {
                        failover.stamp_usage(usage, candidate, idx);
                        let elapsed = started.elapsed().as_millis() as u64;
                        record_thread_usage(self.app, self.request.project_id, self.agent, usage, elapsed);
                    }
                    return self.complete(&call, candidate, reply);
                }
                Err(_) if self.request.stop.is_stopped() => return Err(interrupted_error(self.app)),
                Err(error) => {
                    let acted = self.console.has_acted() || call.has_collected_actions();
                    let has_backup = idx + 1 < candidates.len();
                    failover.on_failure(candidate, UsageLimitGate::can_failover(acted, has_backup), error)?;
                }
            }
        }
        Err(no_provider_error(self.app, &self.request.member.agent_name))
    }

    fn announce(&self, candidate: &ResolvedCandidate) {
        if !self.request.announces {
            return;
        }
        let member = &self.request.member;
        let _ = self.app.emit(
            EPHEMERAL_TURN_AGENT_EVENT,
            EphemeralTurnAgentEvent {
                room_id: self.request.room_id.clone(),
                agent_id: member.agent_id.clone(),
                agent_name: member.agent_name.clone(),
                provider_id: Some(candidate.cli.clone()),
                model: Some(candidate.model.clone()),
            },
        );
    }

    fn build_call(&self, candidate: &ResolvedCandidate) -> Result<AgentCall, FlowError> {
        let request = self.request;
        let adapter = ProviderAdapter::from_config(candidate.provider.clone());
        let mcp = if adapter.has_tools() {
            McpLaunch::for_agent(
                self.app,
                ProjectShell { id: self.origin.project_id, dir: &request.cwd, level: self.level },
                self.agent,
                &request.member.agent_name,
                self.orchestration.as_ref(),
            )?
            .map(|launch| launch.in_room(&request.room_id))
        } else {
            None
        };
        let tool_mode = tool_mode_for(&adapter, mcp.is_some());
        let role = RoomRole {
            locale: self.locale,
            room_instructions: &request.room_instructions,
            agent_instructions: &request.member.profile.extra_instructions,
            flow_context: request.flow_context.as_deref(),
            project_context: self.project_context.as_deref(),
            roster_summary: request.roster_summary.as_deref(),
            planning_note: mode_notes(self.app, &self.origin, tool_mode, self.locale).0,
            is_orchestrator: self.agent == &Agent::ember(),
            tool_mode,
            has_shell: offers_shell(mcp.as_ref()),
        }
        .render();
        let (program, user_args) = candidate.program(self.locale, self.agent)?;
        let resume_session = EphemeralRuntime::global()
            .session_of(&request.room_id, self.agent.as_str())
            .and_then(|stored| decode_provider_session(&stored, &candidate.cli, &candidate.model, None));
        Ok(AgentCall {
            adapter,
            program,
            user_args,
            role,
            model: candidate.model.clone(),
            resume_session,
            item_id: None,
            channel_id: None,
            user_request: Some(request.user_text.clone()),
            mcp,
            has_variables: false,
            collected: StdMutex::default(),
        })
    }

    // Sessão retomada que se perdeu recomeça do zero com o histórico; parada pelo usuário não.
    async fn ask(&self, call: &mut AgentCall) -> Result<Reply, FlowError> {
        let request = self.request;
        let opening = request.opening_prompt.as_deref().unwrap_or(&request.prompt);
        if call.resume_session.is_none() {
            return self.send(call, opening).await.map_err(FlowError::Claude);
        }
        let resumed = self.send(call, &request.prompt).await;
        let lost = !request.stop.is_stopped() && resumed.as_ref().is_err_and(ClaudeError::is_session_loss);
        if !lost {
            return resumed.map_err(FlowError::Claude);
        }
        call.resume_session = None;
        self.send(call, opening).await.map_err(FlowError::Claude)
    }

    async fn send(&self, call: &AgentCall, message: &str) -> Result<Reply, ClaudeError> {
        let access = Access::Project(ProjectAccess {
            dir: &self.request.cwd,
            attachments: &self.attachments,
            extra_dirs: &self.request.member.profile.extra_dirs,
            level: self.level,
            builtin_tools: has_builtin_tools(self.agent),
        });
        let access = if call.adapter.has_tools() { access } else { Access::TextOnly };
        let gate = PermissionGate {
            app: self.app,
            broker: &self.state.permissions,
            agent: self.agent.clone(),
            project_id: self.origin.project_id,
            item_id: None,
            room_id: self.origin.room_id.clone(),
            granted: &self.granted,
            grant_per_session: self.grant_per_session,
        };
        let pid = AtomicU32::new(NO_PID);
        let adapters = self.state.sessions.adapters();
        let turn = call.adapter.run_fresh(access, gate, &pid, call, message, &self.console, adapters);
        tokio::pin!(turn);
        tokio::select! {
            reply = &mut turn => reply,
            () = self.request.stop.stopped() => {
                kill_turn(&pid);
                // O adaptador fecha o que abriu (sessão MCP, processo) antes de o turno ser descartado.
                let closed = tokio::time::timeout(SESSION_CLOSE_GRACE, &mut turn).await;
                kill_turn(&pid);
                closed.unwrap_or_else(|_| Err(ClaudeError::Timeout(SESSION_CLOSE_GRACE)))
            }
        }
    }

    fn complete(
        &self,
        call: &AgentCall,
        candidate: &ResolvedCandidate,
        reply: Reply,
    ) -> Result<EphemeralTurnOutput, FlowError> {
        let request = self.request;
        report_limits(self.app, reply.limits)?;
        if let Some(session_id) = reply.session_id.as_deref().filter(|id| !id.trim().is_empty()) {
            let session = encode_provider_session(&candidate.cli, &candidate.model, None, session_id);
            EphemeralRuntime::global().save_session(self.app, &request.room_id, self.agent.as_str(), session);
        }
        let outcome = call
            .collected
            .lock()
            .map(|mut collected| std::mem::take(&mut *collected))
            .unwrap_or_default();
        let (text, marked) = split_marked_decision(reply.text);
        if let Some(decision) = outcome.decision.or(marked) {
            publish_ephemeral_decision(
                self.app,
                self.state,
                self.agent,
                self.origin.project_id,
                &request.room_id,
                &request.user_text,
                decision,
            )?;
        }
        let activity = if reply.activity.tools.is_empty() && reply.activity.thinking_text.is_none() {
            self.console.take_last_activity()
        } else {
            Some(reply.activity)
        };
        Ok(EphemeralTurnOutput {
            text,
            activity,
            usage: reply.usage,
            delegations: outcome.delegations,
            provider_id: candidate.cli.clone(),
        })
    }
}

fn kill_turn(pid: &AtomicU32) {
    let running = pid.swap(NO_PID, Ordering::SeqCst);
    if running != NO_PID {
        kill_process_tree(running);
    }
}

fn level_of(mode: ExecutionMode) -> PermissionLevel {
    match mode {
        ExecutionMode::Planning => PermissionLevel::Leitura,
        ExecutionMode::Manual => PermissionLevel::Edicao,
        ExecutionMode::Auto | ExecutionMode::Bypass => PermissionLevel::Liberado,
    }
}
