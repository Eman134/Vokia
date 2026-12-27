pub mod antigravity;
pub mod claude;
pub mod codex;
pub mod gemini_cli;
pub mod generic;
pub mod opencode;

mod pty_driver;
mod model;
mod effort;
mod config;
mod registry;
mod seed_upgrade;
mod presets;
mod model_lists;
mod slash_commands;

pub use pty_driver::{pty_drivers, generic_pty_driver, pty_driver_for};
pub use model::{ToolTransport, ModelTier, ModelTiers, ProviderProtocol, ModelGroupingMode, AuthFlowKind, ProviderAuthFlowSpec, ProviderAuthDiagnosticRules};
pub use effort::{ReasoningEffortSpec, effort_rank, validate_reasoning_effort};
pub use config::ProviderConfig;
pub use registry::ProviderRegistry;
pub(crate) use presets::initial_presets;
pub use model_lists::{
    parse_claude_initialize_models, parse_codex_models_cache, parse_json_models,
    parse_models_lines,
};
pub use slash_commands::{parse_claude_initialize_commands, parse_command_list, CommandInvocation, ProviderCommand};
pub use model::{ProviderAuthProbe, ProviderLogoutSpec};
pub use model::GenericCliSpec;
#[cfg(test)]
pub(crate) use presets::initial_providers;

#[cfg(test)]
#[path = "../../tests/provider_connection_tests.rs"]
mod provider_connection_tests;

#[cfg(test)]
#[path = "../../tests/providers_effort_ladder_tests.rs"]
mod effort_ladder_tests;

