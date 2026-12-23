use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicU32;
use std::sync::Mutex as StdMutex;

use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::claude::{Access, ProjectAccess, TurnActivity, TurnUsage};
use crate::i18n::{self, locale_from_app, Locale};
use crate::mcp::ToolScope;
use crate::permissions::{ExecutionMode, PermissionGate, PermissionLevel};
use crate::providers::{ProviderRegistry, ToolTransport};
use crate::session_key::SessionKey;
use crate::state::AppState;

use super::adapters::{resolve_vokia_cli_path, ProviderAdapter};
use super::agent_session::{offers_shell, AgentCall, McpLaunch};
use super::console::ConsoleSink;
use super::fallback::resolve_program_for;
use super::prompts::{shell_prompt_hint, ToolPromptMode};
use super::session_pool::NO_PID;
use super::turns::open_decision;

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
    pub user_text: String,
    pub room_instructions: String,
    pub agent_instructions: String,
}

pub(crate) struct EphemeralTurnOutput {
    pub text: String,
    pub activity: Option<TurnActivity>,
    pub usage: Option<TurnUsage>,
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
    let model = req
        .model
        .filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| provider.default_model.clone());

    let (exec_mode, perm_level) = parse_execution_mode(&req.execution_mode);
    let effective_project_id = req.project_id.unwrap_or(0);
    if effective_project_id == 0 {
        let _ = app_state
            .permissions
            .set_mode(app, effective_project_id, exec_mode);
    }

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

    let tool_mode = tool_mode_for(&adapter, mcp.is_some());
    let role = build_ephemeral_role(
        locale,
        &req.room_instructions,
        &req.agent_instructions,
        tool_mode,
        offers_shell(mcp.as_ref()),
    );

    let call = AgentCall {
        adapter,
        program,
        user_args,
        role,
        model,
        resume_session: None,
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
        granted: &granted,
        grant_per_session: true,
    };

    let pid = AtomicU32::new(NO_PID);
    let key = SessionKey {
        project_id: effective_project_id,
        agent: agent.clone(),
    };
    let console = ConsoleSink::for_ephemeral(app, key, req.room_id.clone());

    let reply = call
        .adapter
        .run_fresh(
            access,
            gate,
            &pid,
            &call,
            &req.prompt,
            &console,
            app_state.sessions.adapters(),
        )
        .await
        .map_err(|e| e.to_string())?;

    // Se o agente abriu uma decisão pelo MCP do Vokia durante a thread, publica no painel de decisões.
    if let Ok(mut outcome) = call.collected.lock() {
        if let Some(decision) = outcome.decision.take() {
            let decision_project_id = req.project_id.unwrap_or(0);
            if decision_project_id > 0 {
                let _ = open_decision(
                    app,
                    &app_state,
                    &agent,
                    decision_project_id,
                    None,
                    &req.user_text,
                    decision,
                );
            }
        }
    }

    let activity = if reply.activity.tools.is_empty() && reply.activity.thinking_text.is_none() {
        console.take_last_activity()
    } else {
        Some(reply.activity)
    };
    Ok(EphemeralTurnOutput {
        text: reply.text,
        activity,
        usage: reply.usage,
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

fn build_ephemeral_role(
    locale: Locale,
    room_instructions: &str,
    agent_instructions: &str,
    tool_mode: ToolPromptMode,
    has_shell: bool,
) -> String {
    let mut parts = Vec::<String>::new();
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
