

mod model;
mod args;
mod handlers;
mod status;
mod catalog;
mod discovery;
mod slash_commands;
mod setup;
mod terminal_setup;
mod connection_test;
mod process;
mod login;
mod env;

pub use model::ProviderConnectionStatus;
pub(crate) use args::ProviderIdArgs;
pub use handlers::*;
pub(crate) use status::{evaluate_provider_status, list_providers_exec, check_provider_status_exec};
pub(crate) use catalog::{get_active_llm_exec, set_active_llm_exec, save_provider_exec, set_provider_enabled_exec, delete_provider_exec};
pub(crate) use discovery::discover_provider_models_exec;
pub(crate) use slash_commands::list_provider_commands_exec;
pub(crate) use setup::{inspect_cli_exec, build_setup_prompt_exec, auto_configure_provider_exec};
pub(crate) use terminal_setup::{prepare_provider_setup_exec, read_provider_setup_exec};
pub(crate) use connection_test::test_provider_config_exec;
pub(crate) use login::{start_provider_login_exec, get_provider_login_state_exec, submit_provider_login_code_exec, cancel_provider_login_exec, logout_provider_exec};
pub(crate) use env::{list_provider_env_exec, set_provider_env_exec, delete_provider_env_exec};
#[cfg(test)]
pub(crate) use args::BuildSetupPromptArgs;
#[cfg(test)]
pub(crate) use setup::{inspect_command, setup_prompt};
