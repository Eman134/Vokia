use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex as StdMutex;
use std::time::Instant;

use tauri::{AppHandle, Emitter, Manager};

use crate::agents::Agent;
use crate::claude::{kill_process_tree, Access, ClaudeError, ProjectAccess, Reply, TurnActivity, TurnUsage};
use crate::commands::ephemeral::{EphemeralTurnAgentEvent, EPHEMERAL_TURN_AGENT_EVENT};
use crate::db::{DbState, OrchestrationSnapshot};
use crate::i18n::{locale_from_app, Locale};
use crate::mcp::Delegation;
use crate::permissions::{ExecutionMode, ExecutionOrigin, PermissionGate};
use crate::providers::{CommandInvocation, ProviderRegistry};
use crate::session_key::SessionKey;
use crate::state::AppState;
use crate::usage::UsageLimitGate;

use super::adapters::ProviderAdapter;
use super::agent_session::{
    decode_provider_session, encode_provider_session, grants_per_session, has_builtin_tools, interrupted_error,
    offers_shell, tool_mode_for, AgentCall, DirectCall, Failover, McpLaunch, ProjectShell, SESSION_CLOSE_GRACE,
};
use super::console::{ConsoleSink, RoomSpeaker};
use super::economy::ModelPolicy;
use super::emit::report_limits;
use super::ephemeral_decision::{
    publish_direct_fallback_decision, publish_ephemeral_decision, split_marked_decision,
};
use super::ephemeral_llm::{record_thread_usage, thread_model};
use super::ephemeral_progress::ProgressRecorder;
use super::ephemeral_role::RoomRole;
use super::ephemeral_routing::ResolvedMember;
use super::ephemeral_runtime::{register_ephemeral_steer, room_dir, EphemeralRuntime, RoomStop};
use super::error::FlowError;
use super::fallback::{
    handle_provider_auth_or_billing, load_global_active_llm, load_global_fallback, mark_cooldown,
    no_provider_error, now_millis_u64, resolve_candidates_with, resolve_model_for_provider,
    schedule_limit_return, LlmTarget, ResolvedCandidate,
};
use super::flow::load_orchestration;
use super::plan_approval::mode_notes;
use super::project_context::{load_project, project_context_without_tree};
use super::session_pool::NO_PID;

const ATTACHMENTS_FOLDER: &str = "attachments";
const MAX_DIRECT_FALLBACK_OPTIONS: usize = 3;

pub(crate) struct EphemeralTurnRequest {
    pub room_id: String,
    pub project_id: Option<i64>,
    pub member: ResolvedMember,
    pub direct_provider: bool,
    pub command: Option<CommandInvocation>,
    pub has_history: bool,
    pub cwd: PathBuf,
    pub cwd_override: Option<String>,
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
    pub fallback_decision_opened: bool,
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
    let providers = app.state::<ProviderRegistry>();
    if request.direct_provider {
        let candidate = resolve_direct_candidate(&request.member.profile, &providers, locale)?;
        runner.console.started();
        let result = runner.run_direct(&candidate, &providers).await;
        runner.console.finished(&result);
        return result;
    }
    let global_active = load_global_active_llm(app);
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
        Some(runner.mode),
        &ModelPolicy { agent: Some(agent.clone()), route: None },
    );
    runner.console.started();
    let mut failover = Failover::new(app, &state, &agent, &profile, global_active.as_ref());
    let result = runner.first_reply(&candidates, &mut failover).await;
    runner.console.finished(&result);
    result
}

pub(crate) fn resolve_direct_candidate(
    profile: &crate::agents::AgentProfile,
    providers: &ProviderRegistry,
    locale: Locale,
) -> Result<ResolvedCandidate, FlowError> {
    let provider = providers.get(&profile.cli).ok().filter(|p| p.enabled).ok_or_else(|| {
        FlowError::CliUnavailable(crate::i18n::format(
            locale,
            "ephemeral.providerDisabled",
            &[("provider", &profile.cli)],
        ))
    })?;
    let base_model = resolve_model_for_provider(&provider, None, &profile.model);
    let reasoning_effort = provider.effort_or_default(profile.reasoning_effort.clone(), None, &base_model);
    let model = provider.resolve_model_with_effort(&base_model, reasoning_effort.as_deref());
    Ok(ResolvedCandidate {
        cli: provider.id.clone(),
        model,
        model_tier: None,
        reasoning_effort,
        command: provider.default_command.clone(),
        provider,
    })
}

fn collect_direct_fallback_options(
    failed: &ResolvedCandidate,
    providers: &ProviderRegistry,
    state: &AppState,
    global_fallback: &[LlmTarget],
    execution_mode: ExecutionMode,
) -> Vec<ResolvedCandidate> {
    let now_ms = now_millis_u64();
    let requires_sandbox = execution_mode == ExecutionMode::Bypass;
    let mut cooldowns = state.cooldowns.lock().unwrap_or_else(|e| e.into_inner());
    let mut seen: HashSet<(String, String)> = HashSet::new();
    seen.insert((failed.cli.clone(), failed.model.clone()));
    let mut options = Vec::new();
    for target in global_fallback {
        let Ok(provider) = providers.get(&target.cli) else {
            continue;
        };
        if !provider.enabled {
            continue;
        }
        if requires_sandbox && !provider.supports_sandbox {
            continue;
        }
        let base_model = resolve_model_for_provider(
            &provider,
            target.model_tier,
            target.model.as_deref().unwrap_or_default(),
        );
        let reasoning_effort =
            provider.effort_or_default(target.reasoning_effort.clone(), target.model_tier, &base_model);
        let model = provider.resolve_model_with_effort(&base_model, reasoning_effort.as_deref());
        if !seen.insert((provider.id.clone(), model.clone())) {
            continue;
        }
        if cooldowns.is_cooling(&provider.id, &model) {
            continue;
        }
        if state.usage.is_model_limited(&provider.id, &model, now_ms)
            && !state.usage.is_provider_using_credits(&provider.id)
        {
            continue;
        }
        options.push(ResolvedCandidate {
            cli: provider.id.clone(),
            model,
            model_tier: target.model_tier,
            reasoning_effort,
            command: provider.default_command.clone(),
            provider,
        });
        if options.len() >= MAX_DIRECT_FALLBACK_OPTIONS {
            break;
        }
    }
    options
}

// Contexto fixo do turno de um agente na thread; cada provedor da lista é tentado com ele até um responder.
struct MemberRunner<'a> {
    app: &'a AppHandle,
    state: &'a AppState,
    locale: Locale,
    request: &'a EphemeralTurnRequest,
    agent: &'a Agent,
    origin: ExecutionOrigin,
    mode: ExecutionMode,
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
        let mode = state.permissions.mode(app, &origin);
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
            mode,
            project_context: project.as_ref().map(project_context_without_tree),
            orchestration: load_orchestration(app)?,
            attachments,
            grant_per_session: grants_per_session(app)?,
            granted: StdMutex::default(),
            console: ConsoleSink::for_room(
                app,
                SessionKey { project_id, agent: agent.clone() },
                RoomSpeaker {
                    room_id: request.room_id.clone(),
                    agent_id: request.member.agent_id.clone(),
                    agent_name: request.member.agent_name.clone(),
                },
                request.announces.then(|| ProgressRecorder::new(app, &request.room_id)),
            ),
        })
    }

    async fn run_direct(
        &self,
        candidate: &ResolvedCandidate,
        providers: &ProviderRegistry,
    ) -> Result<EphemeralTurnOutput, FlowError> {
        self.console.reset_acted();
        self.announce(candidate);
        let mut call = self.build_call(candidate)?;
        let started = Instant::now();
        match self.ask(&mut call).await {
            Ok(mut reply) => {
                if let Some(usage) = reply.usage.as_mut() {
                    usage.provider = Some(candidate.cli.clone());
                    if usage.model.as_deref().is_none_or(|m| m.trim().is_empty()) {
                        usage.model = Some(candidate.model.clone());
                    }
                    let elapsed = started.elapsed().as_millis() as u64;
                    record_thread_usage(self.app, self.request.project_id, self.agent, usage, elapsed);
                }
                self.complete(&call, candidate, reply)
            }
            Err(_) if self.request.stop.is_stopped() => Err(interrupted_error(self.app)),
            Err(error) => {
                let acted = self.console.has_acted() || call.has_collected_actions();
                let retriable = error.is_limit()
                    || error.is_model_unavailable()
                    || error.auth_or_billing().is_some();
                if let Some((err_provider, reason)) = error.auth_or_billing() {
                    let target_provider = err_provider.unwrap_or(&candidate.cli).to_string();
                    handle_provider_auth_or_billing(self.app, self.state, &target_provider, &reason);
                    mark_cooldown(self.state, &candidate.cli, &candidate.model);
                } else if error.is_limit() {
                    let now_ms = now_millis_u64();
                    let resets_at = error.usage_limit().map(|l| l.resets_at).filter(|&r| r > 0);
                    let entry = self.state.usage.mark_limit_reached(
                        &candidate.cli,
                        &candidate.model,
                        resets_at,
                        now_ms,
                    );
                    schedule_limit_return(self.app.clone(), entry.release_at_ms);
                    mark_cooldown(self.state, &candidate.cli, &candidate.model);
                } else if error.is_model_unavailable() {
                    mark_cooldown(self.state, &candidate.cli, &candidate.model);
                }
                if retriable && !acted {
                    let alternatives = collect_direct_fallback_options(
                        candidate,
                        providers,
                        self.state,
                        &load_global_fallback(self.app),
                        self.mode,
                    );
                    if !alternatives.is_empty() {
                        let reason = error.user_message_in(self.locale);
                        publish_direct_fallback_decision(
                            self.app,
                            self.state,
                            self.locale,
                            self.agent,
                            self.origin.project_id,
                            &self.request.room_id,
                            self.request.cwd_override.clone(),
                            candidate,
                            &reason,
                            &alternatives,
                        )?;
                        return Ok(EphemeralTurnOutput {
                            text: String::new(),
                            activity: None,
                            usage: None,
                            delegations: Vec::new(),
                            provider_id: candidate.cli.clone(),
                            fallback_decision_opened: true,
                        });
                    }
                }
                Err(error)
            }
        }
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
        let member = &self.request.member;
        if let Some(db) = self.app.state::<DbState>().db().filter(|_| self.request.announces) {
            let _ = db.begin_ephemeral_progress(
                &self.request.room_id,
                &member.agent_id,
                &member.agent_name,
                &candidate.cli,
                &candidate.model,
            );
        }
        let _ = self.app.emit(
            EPHEMERAL_TURN_AGENT_EVENT,
            EphemeralTurnAgentEvent {
                room_id: self.request.room_id.clone(),
                agent_id: member.agent_id.clone(),
                agent_name: member.agent_name.clone(),
                provider_id: Some(candidate.cli.clone()),
                model: Some(candidate.model.clone()),
                branch: !self.request.announces,
            },
        );
    }

    fn build_call(&self, candidate: &ResolvedCandidate) -> Result<AgentCall, FlowError> {
        let request = self.request;
        let adapter = ProviderAdapter::from_config(candidate.provider.clone());
        let mcp = if adapter.has_tools() {
            McpLaunch::for_agent(
                self.app,
                ProjectShell { id: self.origin.project_id, dir: &request.cwd },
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
            agent_instructions: if request.direct_provider {
                ""
            } else {
                &request.member.profile.extra_instructions
            },
            flow_context: if request.direct_provider {
                None
            } else {
                request.flow_context.as_deref()
            },
            project_context: self.project_context.as_deref(),
            roster_summary: if request.direct_provider {
                None
            } else {
                request.roster_summary.as_deref()
            },
            planning_note: mode_notes(self.app, &self.origin, tool_mode, self.locale).0,
            is_orchestrator: !request.direct_provider && self.agent == &Agent::ember(),
            tool_mode,
            has_shell: offers_shell(mcp.as_ref()),
        }
        .render();
        let (program, user_args) = candidate.program(self.locale, self.agent)?;
        let session_owner = if request.direct_provider {
            format!("provider:{}", candidate.cli)
        } else {
            self.agent.as_str().to_string()
        };
        let session_slot = request
            .direct_provider
            .then_some(candidate.reasoning_effort.as_deref())
            .flatten();
        let resume_session = EphemeralRuntime::global()
            .session_of(&request.room_id, &session_owner)
            .and_then(|stored| decode_provider_session(&stored, &candidate.cli, &candidate.model, session_slot));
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
            direct: request
                .direct_provider
                .then(|| DirectCall { command: request.command.clone(), has_history: request.has_history }),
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
            mode: self.mode,
            builtin_tools: self.request.direct_provider || has_builtin_tools(self.agent),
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
        let mut steer_registration = call.adapter.supports_ephemeral_steer().then(|| {
            register_ephemeral_steer(
                &self.request.room_id,
                &self.request.member.agent_id,
                &self.request.member.agent_name,
            )
        });
        let steer_rx = steer_registration.as_mut().map(|(_, rx)| rx);
        let turn = call.adapter.run_fresh_with_steer(
            access,
            gate,
            &pid,
            call,
            message,
            &self.console,
            adapters,
            steer_rx,
        );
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
        let resumable = !request.direct_provider || call.keeps_session();
        if let Some(session_id) = reply.session_id.as_deref().filter(|id| resumable && !id.trim().is_empty()) {
            let session_owner = if request.direct_provider {
                format!("provider:{}", candidate.cli)
            } else {
                self.agent.as_str().to_string()
            };
            let session_slot = request
                .direct_provider
                .then_some(candidate.reasoning_effort.as_deref())
                .flatten();
            let session = encode_provider_session(&candidate.cli, &candidate.model, session_slot, session_id);
            EphemeralRuntime::global().save_session(self.app, &request.room_id, &session_owner, session);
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
            fallback_decision_opened: false,
        })
    }
}

fn kill_turn(pid: &AtomicU32) {
    let running = pid.swap(NO_PID, Ordering::SeqCst);
    if running != NO_PID {
        kill_process_tree(running);
    }
}
