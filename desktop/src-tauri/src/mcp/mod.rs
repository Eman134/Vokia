mod agent_view;
pub mod catalog;
pub mod connections;
mod external;
mod protocol;
mod registry;
mod server;
mod slot;
pub mod stdio_relay;
pub(crate) mod tools;

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use tauri::AppHandle;

pub use external::{ExternalMcpServer, McpToolClient};
pub use registry::{random_hex, Binding, RandomnessUnavailable, ShellAccess};
#[cfg(test)]
pub use registry::Token;
pub use server::{McpConfigFile, McpServer, McpSession};
pub use stdio_relay::{
    McpRelayManager, RelayEndpoint, RelaySessionGuard, StdioMcpServerConfig, VokiaMcpBridge,
};
pub use tools::ToolScope;
pub(crate) use tools::MAX_DELEGATIONS_PER_REPLY;
pub(crate) use slot::is_consult_kind;
pub use slot::{Delegation, DelegationIntent, ExchangeOutcome, ExchangeSlot, SlotDecision, MAX_QUESTIONS_PER_ROUND};

pub const SERVER_NAME: &str = "vokia";
pub const CONFIG_DIR: &str = "mcp";

#[derive(Debug)]
pub enum McpError {
    Bind(io::Error),
    BindTimeout,
    Randomness(RandomnessUnavailable),
    ConfigFile(io::Error),
}

impl fmt::Display for McpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            McpError::Bind(error) => {
                write!(f, "não foi possível abrir o servidor MCP local: {error}")
            }
            McpError::BindTimeout => write!(f, "o servidor MCP local não abriu a tempo"),
            McpError::Randomness(error) => write!(f, "{error}"),
            McpError::ConfigFile(error) => {
                write!(f, "não foi possível gravar a configuração do MCP: {error}")
            }
        }
    }
}

// Sobras de um app que caiu levam o token da sessão; a pasta inexistente já é o resultado desejado.
pub fn clear_stale_configs(app_data_dir: &Path) {
    let _ = fs::remove_dir_all(app_data_dir.join(CONFIG_DIR));
}

pub struct McpState(Result<McpServer, McpError>);

impl McpState {
    pub fn start(app: AppHandle) -> McpState {
        let server = tauri::async_runtime::block_on(McpServer::start());
        if let Ok(server) = &server {
            server.attach(app);
        }
        McpState(server)
    }

    pub fn server(&self) -> Option<&McpServer> {
        self.0.as_ref().ok()
    }

}

#[cfg(test)]
#[path = "../../tests/mcp_server_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/mcp_support.rs"]
pub(crate) mod support;

#[cfg(test)]
#[path = "../../tests/mcp_backlog_tests.rs"]
mod backlog_tests;

#[cfg(test)]
#[path = "../../tests/mcp_advisor_tests.rs"]
mod advisor_tests;

#[cfg(test)]
#[path = "../../tests/mcp_card_workspace_tests.rs"]
mod card_workspace_tests;

#[cfg(test)]
#[path = "../../tests/mcp_git_refs_tests.rs"]
mod git_refs_tests;

#[cfg(test)]
#[path = "../../tests/mcp_chosen_worktree_tests.rs"]
mod chosen_worktree_tests;

#[cfg(test)]
#[path = "../../tests/mcp_issue_sync_tests.rs"]
mod issue_sync_tests;

#[cfg(test)]
#[path = "../../tests/mcp_decision_tests.rs"]
mod decision_tests;

#[cfg(test)]
#[path = "../../tests/mcp_thread_origin_tests.rs"]
mod thread_origin_tests;

#[cfg(test)]
#[path = "../../tests/mcp_firecrawl_tests.rs"]
mod firecrawl_tests;

#[cfg(test)]
#[path = "../../tests/mcp_artifact_link_tests.rs"]
mod artifact_link_tests;

#[cfg(test)]
#[path = "../../tests/mcp_artifact_triage_tests.rs"]
mod artifact_triage_tests;

#[cfg(test)]
#[path = "../../tests/mcp_code_search_tests.rs"]
mod code_search_tests;

#[cfg(test)]
#[path = "../../tests/mcp_agent_sections_tests.rs"]
mod agent_sections_tests;

#[cfg(test)]
#[path = "../../tests/mcp_proposal_tests.rs"]
mod proposal_tests;

#[cfg(test)]
#[path = "../../tests/mcp_delegation_tests.rs"]
mod delegation_tests;

#[cfg(test)]
#[path = "../../tests/mcp_variables_tests.rs"]
mod variables_tests;

#[cfg(test)]
#[path = "../../tests/mcp_update_card_tests.rs"]
mod update_card_tests;

#[cfg(test)]
#[path = "../../tests/mcp_duplicate_card_tests.rs"]
mod duplicate_card_tests;
#[cfg(test)]
#[path = "../../tests/mcp_multicard_routing_tests.rs"]
mod multicard_routing_tests;

#[cfg(test)]
#[path = "../../tests/mcp_task_card_updates_tests.rs"]
mod task_card_updates_tests;
#[cfg(test)]
#[path = "../../tests/mcp_stage_parity_tests.rs"]
mod stage_parity_tests;

#[cfg(test)]
#[path = "../../tests/mcp_orchestration_tests.rs"]
mod orchestration_tests;

#[cfg(test)]
#[path = "../../tests/mcp_user_request_tests.rs"]
mod user_request_tests;

#[cfg(test)]
#[path = "../../tests/mcp_stage_brief_tests.rs"]
mod stage_brief_tests;

#[cfg(test)]
#[path = "../../tests/mcp_memory_graph_tests.rs"]
mod memory_graph_tests;

#[cfg(test)]
#[path = "../../tests/mcp_shell_tests.rs"]
mod shell_tests;

#[cfg(test)]
#[path = "../../tests/mcp_problem_report_tests.rs"]
mod problem_report_tests;

#[cfg(test)]
#[path = "../../tests/mcp_agent_tier_tests.rs"]
mod agent_tier_tests;

#[cfg(test)]
#[path = "../../tests/mcp_economy_model_tests.rs"]
mod economy_model_tests;

#[cfg(test)]
#[path = "../../tests/mcp_provider_efforts_tests.rs"]
mod provider_efforts_tests;

#[cfg(test)]
#[path = "../../tests/mcp_btw_tests.rs"]
mod btw_tests;

#[cfg(test)]
#[path = "../../tests/mcp_inbox_tests.rs"]
mod inbox_tests;

#[cfg(test)]
#[path = "../../tests/mcp_prototype_tests.rs"]
mod prototype_tests;

#[cfg(test)]
#[path = "../../tests/mcp_prototype_archive_tests.rs"]
mod prototype_archive_tests;

#[cfg(test)]
#[path = "../../tests/mcp_command_confirmation_tests.rs"]
mod command_confirmation_tests;

#[cfg(test)]
#[path = "../../tests/mcp_journey_flow_tests.rs"]
mod journey_flow_tests;

#[cfg(test)]
#[path = "../../tests/mcp_planning_tests.rs"]
mod planning_tests;

#[cfg(test)]
#[path = "../../tests/mcp_search_workspace_tests.rs"]
mod search_workspace_tests;

#[cfg(test)]
#[path = "../../tests/mcp_call_recap_tests.rs"]
mod call_recap_tests;

#[cfg(test)]
#[path = "../../tests/mcp_thread_error_tests.rs"]
mod thread_error_tests;

#[cfg(test)]
#[path = "../../tests/mcp_queue_tests.rs"]
mod queue_tests;

#[cfg(test)]
#[path = "../../tests/mcp_provider_commands_tests.rs"]
mod provider_commands_tests;
#[cfg(test)]
#[path = "../../tests/mcp_provider_setup_tests.rs"]
mod provider_setup_tests;

#[cfg(test)]
#[path = "../../tests/mcp_unread_tests.rs"]
mod unread_tests;

#[cfg(test)]
#[path = "../../tests/mcp_pinned_threads_tests.rs"]
mod pinned_threads_tests;

#[cfg(test)]
#[path = "../../tests/mcp_portability_tests.rs"]
mod portability_tests;

#[cfg(test)]
#[path = "../../tests/mcp_artifact_origin_tests.rs"]
mod artifact_origin_tests;
