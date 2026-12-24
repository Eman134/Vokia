use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::claude::{kill_process_tree, Access, ClaudeError, ProjectAccess, TurnActivity, TurnUsage};
use crate::i18n::{self, locale_from_app, Locale};
use crate::mcp::{Delegation, ToolScope};
use crate::permissions::{ExecutionMode, PermissionGate, PermissionLevel};
use crate::providers::{ProviderRegistry, ToolTransport};
use crate::session_key::SessionKey;
use crate::state::AppState;

use super::adapters::{resolve_vokia_cli_path, ProviderAdapter};
use super::agent_session::{offers_shell, AgentCall, McpLaunch};
use super::console::ConsoleSink;
use super::ephemeral_decision::{publish_ephemeral_decision, split_marked_decision};
use super::ephemeral_llm::{record_thread_usage, thread_model};
use super::fallback::{load_global_active_llm, resolve_program_for};
use super::project_context::{load_project, project_context_without_tree};
use super::prompts::{shell_prompt_hint, ToolPromptMode};
use super::session_pool::NO_PID;

const RUNTIME_STATE_FILE: &str = "runtime_state.json";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InFlightEphemeralTurn {
    pub room_id: String,
    pub text: String,
    pub cwd_override: Option<String>,
    pub execution_mode: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct PersistedEphemeralRuntime {
    #[serde(default)]
    sessions: HashMap<String, String>,
    #[serde(default)]
    in_flight: HashMap<String, InFlightEphemeralTurn>,
}

struct EphemeralRuntime {
    active_pids: StdMutex<HashMap<String, Vec<Arc<AtomicU32>>>>,
    sessions: StdMutex<HashMap<String, String>>,
    in_flight: StdMutex<HashMap<String, InFlightEphemeralTurn>>,
    stops: AtomicU64,
}

fn session_key(room_id: &str, agent_id: &str) -> String {
    format!("{room_id}::{agent_id}")
}

fn runtime_state_path(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("vokia"))
        .join("ephemeral")
        .join(RUNTIME_STATE_FILE)
}

impl EphemeralRuntime {
    fn global() -> &'static Self {
        static RUNTIME: OnceLock<EphemeralRuntime> = OnceLock::new();
        RUNTIME.get_or_init(|| Self {
            active_pids: StdMutex::new(HashMap::new()),
            sessions: StdMutex::new(HashMap::new()),
            in_flight: StdMutex::new(HashMap::new()),
            stops: AtomicU64::new(0),
        })
    }

    fn persist(&self, app: &AppHandle) {
        let sessions = self.sessions.lock().map(|m| m.clone()).unwrap_or_default();
        let in_flight = self.in_flight.lock().map(|m| m.clone()).unwrap_or_default();
        let payload = PersistedEphemeralRuntime {
            sessions,
            in_flight,
        };
        let path = runtime_state_path(app);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&payload) {
            let _ = std::fs::write(path, json);
        }
    }

    fn load_from_disk(&self, app: &AppHandle) -> Vec<InFlightEphemeralTurn> {
        let path = runtime_state_path(app);
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Vec::new();
        };
        let Ok(parsed) = serde_json::from_str::<PersistedEphemeralRuntime>(&raw) else {
            return Vec::new();
        };
        if let Ok(mut map) = self.sessions.lock() {
            map.extend(parsed.sessions);
        }
        let interrupted: Vec<InFlightEphemeralTurn> = parsed.in_flight.into_values().collect();
        if let Ok(mut map) = self.in_flight.lock() {
            map.clear();
        }
        self.persist(app);
        interrupted
    }

    fn register_pid(&self, room_id: &str, pid: Arc<AtomicU32>) {
        if let Ok(mut map) = self.active_pids.lock() {
            map.entry(room_id.to_string()).or_default().push(pid);
        }
    }

    fn unregister_pid(&self, room_id: &str, pid: &Arc<AtomicU32>) {
        if let Ok(mut map) = self.active_pids.lock() {
            if let Some(list) = map.get_mut(room_id) {
                list.retain(|entry| !Arc::ptr_eq(entry, pid));
                if list.is_empty() {
                    map.remove(room_id);
                }
            }
        }
    }

    fn stop(&self, room_id: &str) -> bool {
        let pids = self
            .active_pids
            .lock()
            .ok()
            .and_then(|map| map.get(room_id).cloned())
            .unwrap_or_default();
        self.stops.fetch_add(1, Ordering::SeqCst);
        let mut killed = false;
        for pid_arc in pids {
            let pid = pid_arc.load(Ordering::SeqCst);
            if pid != NO_PID {
                kill_process_tree(pid);
                killed = true;
            }
        }
        killed
    }

    fn session_of(&self, room_id: &str, agent_id: &str) -> Option<String> {
        let key = session_key(room_id, agent_id);
        self.sessions
            .lock()
            .ok()
            .and_then(|map| map.get(&key).cloned())
    }

    fn save_session(&self, app: &AppHandle, room_id: &str, agent_id: &str, session_id: String) {
        if session_id.trim().is_empty() {
            return;
        }
        let key = session_key(room_id, agent_id);
        if let Ok(mut map) = self.sessions.lock() {
            map.insert(key, session_id);
        }
        self.persist(app);
    }

    fn clear_room_sessions(&self, app: &AppHandle, room_id: &str) {
        let prefix = format!("{room_id}::");
        if let Ok(mut map) = self.sessions.lock() {
            map.retain(|k, _| !k.starts_with(&prefix));
        }
        if let Ok(mut map) = self.in_flight.lock() {
            map.remove(room_id);
        }
        self.persist(app);
    }
}

pub(crate) fn stop_ephemeral_turn(room_id: &str) -> bool {
    EphemeralRuntime::global().stop(room_id)
}

pub(crate) fn clear_ephemeral_sessions(app: &AppHandle, room_id: &str) {
    EphemeralRuntime::global().clear_room_sessions(app, room_id);
}

pub(crate) fn has_ephemeral_session(room_id: &str, agent_id: &str) -> bool {
    EphemeralRuntime::global()
        .session_of(room_id, agent_id)
        .is_some()
}

pub(crate) fn mark_ephemeral_in_flight(app: &AppHandle, turn: InFlightEphemeralTurn) {
    let runtime = EphemeralRuntime::global();
    if let Ok(mut map) = runtime.in_flight.lock() {
        map.insert(turn.room_id.clone(), turn);
    }
    runtime.persist(app);
}

pub(crate) fn clear_ephemeral_in_flight(app: &AppHandle, room_id: &str) {
    let runtime = EphemeralRuntime::global();
    if let Ok(mut map) = runtime.in_flight.lock() {
        map.remove(room_id);
    }
    runtime.persist(app);
}

/// Restaura `session_id`s salvos e retoma turnos ephemeral interrompidos ao reiniciar o app.
pub(crate) async fn restore_ephemeral_runtime(app: AppHandle) {
    let interrupted = EphemeralRuntime::global().load_from_disk(&app);
    for turn in interrupted {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = crate::commands::ephemeral::resume_interrupted_ephemeral_turn(handle, turn).await;
        });
    }
}

pub(crate) struct EphemeralTurnRequest {
    pub room_id: String,
    pub project_id: Option<i64>,
    pub agent_id: String,
    pub agent_name: String,
    pub provider_id: String,
    pub model: Option<String>,
    pub cwd: PathBuf,
    pub execution_mode: String,
    pub prompt: String,
    // Mensagem com o histórico da thread, usada quando a sessão a retomar não existe mais.
    pub opening_prompt: Option<String>,
    pub user_text: String,
    pub room_instructions: String,
    pub agent_instructions: String,
    pub flow_context: Option<String>,
    pub roster_summary: Option<String>,
}

pub(crate) struct EphemeralTurnOutput {
    pub text: String,
    pub activity: Option<TurnActivity>,
    pub usage: Option<TurnUsage>,
    pub delegations: Vec<Delegation>,
}

pub(crate) async fn run_ephemeral_turn(
    app: &AppHandle,
    req: EphemeralTurnRequest,
) -> Result<EphemeralTurnOutput, String> {
    let locale = locale_from_app(app);
    let providers = app.state::<ProviderRegistry>();
    let app_state = app.state::<AppState>();

    let adapter = ProviderAdapter::from_cli(locale, &req.provider_id, &providers)
        .map_err(|e| e.to_string())?;
    let provider = adapter.config().clone();
    let agent = Agent::from_stored(&req.agent_id).unwrap_or_else(Agent::ember);
    let (program, user_args) = resolve_program_for(locale, &agent, &provider.default_command)
        .map_err(|e| e.to_string())?;
    let model = thread_model(&provider, req.model.as_deref(), load_global_active_llm(app).as_ref());

    let (exec_mode, perm_level) = parse_execution_mode(&req.execution_mode);
    let effective_project_id = req.project_id.unwrap_or(0);
    let _ = app_state
        .permissions
        .set_mode(app, effective_project_id, exec_mode);

    let shell_dir = (perm_level == PermissionLevel::Liberado).then_some(req.cwd.as_path());
    let mcp = if adapter.has_tools() {
        McpLaunch::new(
            app,
            effective_project_id,
            &agent,
            &req.agent_name,
            ToolScope::Coordinator,
            shell_dir,
        )
        .map_err(|e| e.to_string())?
    } else {
        None
    };

    let project_ctx = req.project_id.and_then(|pid| {
        load_project(app, pid)
            .ok()
            .map(|p| project_context_without_tree(&p))
    });

    let tool_mode = tool_mode_for(&adapter, mcp.is_some());
    let role = build_ephemeral_role(
        locale,
        &req.room_instructions,
        &req.agent_instructions,
        req.flow_context.as_deref(),
        project_ctx.as_deref(),
        req.roster_summary.as_deref(),
        agent == Agent::ember(),
        tool_mode,
        offers_shell(mcp.as_ref()),
    );

    let runtime = EphemeralRuntime::global();
    let resume_session = runtime.session_of(&req.room_id, agent.as_str());

    let mut call = AgentCall {
        adapter,
        program,
        user_args,
        role,
        model,
        resume_session,
        item_id: None,
        channel_id: None,
        user_request: Some(req.user_text.clone()),
        mcp,
        has_variables: false,
        collected: StdMutex::default(),
    };

    let attachments_dir = attachments_dir_for(app, &req.room_id);
    let _ = std::fs::create_dir_all(&req.cwd);
    let _ = std::fs::create_dir_all(&attachments_dir);

    let access = Access::Project(ProjectAccess {
        dir: &req.cwd,
        attachments: &attachments_dir,
        extra_dirs: &[],
        level: perm_level,
        builtin_tools: true,
    });

    let granted = StdMutex::new(HashSet::<String>::new());
    let gate = PermissionGate {
        app,
        broker: &app_state.permissions,
        agent: agent.clone(),
        project_id: effective_project_id,
        item_id: None,
        room_id: Some(req.room_id.clone()),
        granted: &granted,
        grant_per_session: true,
    };

    let pid = Arc::new(AtomicU32::new(NO_PID));
    runtime.register_pid(&req.room_id, Arc::clone(&pid));

    let key = SessionKey {
        project_id: effective_project_id,
        agent: agent.clone(),
    };
    let console = ConsoleSink::for_ephemeral(app, key, req.room_id.clone());

    let adapters = app_state.sessions.adapters();
    let stops = runtime.stops.load(Ordering::SeqCst);
    let started = Instant::now();
    let mut reply_result = call
        .adapter
        .run_fresh(access, gate.clone(), &pid, &call, &req.prompt, &console, adapters)
        .await;
    let lost_session = call.resume_session.is_some()
        && runtime.stops.load(Ordering::SeqCst) == stops
        && reply_result.as_ref().is_err_and(ClaudeError::is_session_loss);
    if lost_session {
        call.resume_session = None;
        let opening = req.opening_prompt.as_deref().unwrap_or(&req.prompt);
        reply_result = call.adapter.run_fresh(access, gate, &pid, &call, opening, &console, adapters).await;
    }

    runtime.unregister_pid(&req.room_id, &pid);
    let mut reply = reply_result.map_err(|e| e.to_string())?;
    if let Some(usage) = reply.usage.as_mut() {
        record_thread_usage(app, req.project_id, &agent, usage, started.elapsed().as_millis() as u64);
    }

    if let Some(sid) = reply.session_id.clone() {
        runtime.save_session(app, &req.room_id, agent.as_str(), sid);
    }

    let mut delegations = Vec::new();
    let (text, mut decision) = split_marked_decision(reply.text);
    if let Ok(mut outcome) = call.collected.lock() {
        decision = outcome.decision.take().or(decision);
        delegations = std::mem::take(&mut outcome.delegations);
    }
    if let Some(decision) = decision {
        publish_ephemeral_decision(
            app,
            &app_state,
            &agent,
            effective_project_id,
            &req.room_id,
            &req.user_text,
            decision,
        );
    }

    let activity = if reply.activity.tools.is_empty() && reply.activity.thinking_text.is_none() {
        console.take_last_activity()
    } else {
        Some(reply.activity)
    };
    Ok(EphemeralTurnOutput {
        text,
        activity,
        usage: reply.usage,
        delegations,
    })
}

fn parse_execution_mode(mode: &str) -> (ExecutionMode, PermissionLevel) {
    match mode.trim().to_ascii_lowercase().as_str() {
        "planejamento" | "planning" => (ExecutionMode::Planning, PermissionLevel::Leitura),
        "manual" => (ExecutionMode::Manual, PermissionLevel::Edicao),
        "bypass" => (ExecutionMode::Bypass, PermissionLevel::Liberado),
        _ => (ExecutionMode::Auto, PermissionLevel::Liberado),
    }
}

fn tool_mode_for(adapter: &ProviderAdapter, has_mcp: bool) -> ToolPromptMode {
    match adapter.tool_transport() {
        ToolTransport::McpNative if has_mcp => ToolPromptMode::Mcp,
        ToolTransport::VokiaCli if has_mcp && resolve_vokia_cli_path().is_some() => {
            ToolPromptMode::VokiaCli
        }
        _ => ToolPromptMode::None,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_ephemeral_role(
    locale: Locale,
    room_instructions: &str,
    agent_instructions: &str,
    flow_context: Option<&str>,
    project_context: Option<&str>,
    roster_summary: Option<&str>,
    is_orchestrator: bool,
    tool_mode: ToolPromptMode,
    has_shell: bool,
) -> String {
    let mut parts = Vec::<String>::new();
    if let Some(ctx) = flow_context {
        if !ctx.trim().is_empty() {
            parts.push(format!("[Contexto da thread]\n{}", ctx.trim()));
        }
    }
    match tool_mode {
        ToolPromptMode::Mcp => {
            parts.push(i18n::text(locale, "prompts.toolsRule").to_string());
            parts.push(i18n::text(locale, "prompts.decisionRule").to_string());
            let shell_hint = shell_prompt_hint(tool_mode, has_shell, locale);
            if !shell_hint.trim().is_empty() {
                parts.push(shell_hint.trim().to_string());
            }
        }
        ToolPromptMode::VokiaCli => {
            parts.push(i18n::text(locale, "prompts.toolsRuleVokiaCli").to_string());
            parts.push(i18n::text(locale, "prompts.decisionRule").to_string());
        }
        ToolPromptMode::None => {}
    }
    if let Some(roster) = roster_summary {
        parts.push(format!(
            "{}\n\n{}\n{}",
            i18n::text(locale, "prompts.delegationRule"),
            i18n::text(locale, "ephemeral.availableAgents"),
            roster
        ));
        if is_orchestrator && tool_mode != ToolPromptMode::None {
            parts.push(i18n::text(locale, "prompts.broadcastRule").to_string());
        }
    }
    if let Some(ctx) = project_context {
        if !ctx.trim().is_empty() {
            parts.push(ctx.trim().to_string());
        }
    }
    if !room_instructions.trim().is_empty() {
        parts.push(format!(
            "{}\n{}",
            i18n::text(locale, "ephemeral.roomInstructions"),
            room_instructions.trim()
        ));
    }
    if !agent_instructions.trim().is_empty() {
        parts.push(format!(
            "{}\n{}",
            i18n::text(locale, "ephemeral.agentInstructions"),
            agent_instructions.trim()
        ));
    }
    parts.join("\n\n")
}

fn attachments_dir_for(app: &AppHandle, room_id: &str) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("vokia"))
        .join("ephemeral")
        .join(room_id)
        .join("attachments")
}

#[cfg(test)]
mod tests {
    use super::parse_execution_mode;
    use crate::permissions::{ExecutionMode, PermissionLevel};

    #[test]
    fn maps_execution_modes_to_permission_levels() {
        assert_eq!(
            parse_execution_mode("auto"),
            (ExecutionMode::Auto, PermissionLevel::Liberado)
        );
        assert_eq!(
            parse_execution_mode("bypass"),
            (ExecutionMode::Bypass, PermissionLevel::Liberado)
        );
        assert_eq!(
            parse_execution_mode("manual"),
            (ExecutionMode::Manual, PermissionLevel::Edicao)
        );
        assert_eq!(
            parse_execution_mode("planejamento"),
            (ExecutionMode::Planning, PermissionLevel::Leitura)
        );
    }
}
