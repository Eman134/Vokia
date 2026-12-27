pub(crate) mod acp;
#[cfg(test)]
pub(crate) mod antigravity;
#[cfg(not(test))]
mod antigravity;
mod claude;
mod cli_process;
#[cfg(test)]
pub(crate) mod codex;
#[cfg(not(test))]
mod codex;
pub(crate) mod codex_app_server;
mod fresh;
mod generic;
mod live;
mod mcp_slot;
mod opencode;
mod provider;
mod runtime_pool;
pub(crate) mod turn_session;
mod vokia_cli;
pub(super) mod isolation;

use super::console::ConsoleSink;

pub(super) use cli_process::run_cli_process;
pub(in crate::orchestrator) use provider::ProviderAdapter;
pub(in crate::orchestrator) use turn_session::TurnSession;
pub(crate) use runtime_pool::{test_persistent_provider, AdapterRuntimePool};
pub(crate) use vokia_cli::{
    inject_optional_vokia_env, inject_vokia_cli_env, inject_vokia_cli_env_parts,
    resolve_vokia_cli_path,
};

#[cfg(test)]
#[path = "../../../tests/adapters_tests.rs"]
mod adapters_tests;
