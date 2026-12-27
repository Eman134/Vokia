use tauri::{AppHandle, State};

use crate::agents::AgentRegistry;
use crate::orchestrator::fallback::LlmTarget;
use crate::provider_auth::{
    ProviderLoginState, ProviderLogoutResult,
};
use crate::provider_env::ProviderEnvVarView;
use crate::providers::{
    ModelTier, ProviderCommand, ProviderConfig, ProviderRegistry,
};

use super::args::{BuildSetupPromptArgs, DeleteProviderEnvArgs, InspectCliArgs, OptionalProviderIdArgs, ProviderCommandsArgs, ProviderIdArgs, SaveProviderArgs, SetActiveLlmArgs, SetProviderEnabledArgs, SetProviderEnvArgs, StartProviderLoginArgs, SubmitProviderLoginCodeArgs, TestProviderConfigArgs};
use super::catalog::{delete_provider_impl, get_active_llm_exec, save_provider_exec, set_active_llm_exec, set_provider_enabled_exec};
use super::connection_test::test_provider_config_exec;
use super::discovery::discover_provider_models_exec;
use super::env::{delete_provider_env_exec, list_provider_env_exec, set_provider_env_exec};
use super::login::{cancel_provider_login_exec, get_provider_login_state_exec, logout_provider_exec, start_provider_login_exec, submit_provider_login_code_exec};
use super::model::{DiscoverModelsResult, InspectCliResult, PreparedProviderSetup, ProviderSetupResult, ProviderStatusSummary, ProviderWithStatus, TestProviderResult};
use super::slash_commands::list_provider_commands_exec;
use super::setup::{auto_configure_provider_exec, build_setup_prompt_exec, inspect_cli_exec};
use super::terminal_setup::{prepare_provider_setup_exec, read_provider_setup_exec};
use super::status::{check_provider_status_exec, list_providers_exec};

// Comando síncrono roda na thread da janela: procurar e executar CLIs ali congela a interface inteira.
async fn off_window_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn list_providers(app: AppHandle) -> Result<Vec<ProviderWithStatus>, String> {
    off_window_thread(move || list_providers_exec(&app)).await
}

#[tauri::command]
pub async fn check_provider_status(
    app: AppHandle,
    id: Option<String>,
) -> Result<Vec<ProviderStatusSummary>, String> {
    off_window_thread(move || check_provider_status_exec(&app, OptionalProviderIdArgs { id })).await
}

#[tauri::command]
pub fn get_active_llm(app: AppHandle) -> Result<Option<LlmTarget>, String> {
    get_active_llm_exec(&app)
}

#[tauri::command]
pub async fn set_active_llm(
    app: AppHandle,
    cli: String,
    model_tier: Option<ModelTier>,
    model: Option<String>,
    reasoning_effort: Option<String>,
) -> Result<LlmTarget, String> {
    set_active_llm_exec(
        &app,
        SetActiveLlmArgs {
            cli,
            model_tier,
            model,
            reasoning_effort,
        },
    )
    .await
}

#[tauri::command]
pub async fn save_provider(app: AppHandle, config: ProviderConfig) -> Result<ProviderConfig, String> {
    save_provider_exec(&app, SaveProviderArgs { config }).await
}

#[tauri::command]
pub fn set_provider_enabled(
    app: AppHandle,
    id: String,
    enabled: bool,
    reason: Option<String>,
) -> Result<ProviderConfig, String> {
    set_provider_enabled_exec(&app, SetProviderEnabledArgs { id, enabled, reason })
}

#[tauri::command]
pub fn delete_provider(
    providers: State<'_, ProviderRegistry>,
    agents: State<'_, AgentRegistry>,
    id: String,
) -> Result<(), String> {
    delete_provider_impl(crate::i18n::Locale::PtBr, &providers, &agents, &id)
}

#[tauri::command]
pub async fn discover_provider_models(
    app: AppHandle,
    id: String,
) -> Result<DiscoverModelsResult, String> {
    discover_provider_models_exec(&app, ProviderIdArgs { id }).await
}

#[tauri::command]
pub async fn list_provider_commands(
    app: AppHandle,
    id: String,
    project_id: Option<i64>,
) -> Result<Vec<ProviderCommand>, String> {
    list_provider_commands_exec(&app, ProviderCommandsArgs { id, project_id }).await
}

#[tauri::command]
pub async fn inspect_cli(app: AppHandle, command: String) -> Result<InspectCliResult, String> {
    inspect_cli_exec(&app, InspectCliArgs { command }).await
}

#[tauri::command]
pub fn build_setup_prompt(app: AppHandle, cli_name: String, command: String, help_text: String) -> String {
    build_setup_prompt_exec(&app, BuildSetupPromptArgs {
        cli_name,
        command,
        help_text,
    })
}

#[tauri::command]
pub async fn prepare_provider_setup(app: AppHandle, command: String) -> Result<PreparedProviderSetup, String> {
    prepare_provider_setup_exec(&app, InspectCliArgs { command }).await
}

#[tauri::command]
pub fn read_provider_setup(app: AppHandle, command: String) -> Result<ProviderSetupResult, String> {
    read_provider_setup_exec(&app, InspectCliArgs { command })
}

#[tauri::command]
pub async fn test_provider_config(
    app: AppHandle,
    config: ProviderConfig,
    model: Option<String>,
) -> Result<TestProviderResult, String> {
    test_provider_config_exec(&app, TestProviderConfigArgs { config, model }).await
}

#[tauri::command]
pub async fn auto_configure_provider(
    app: AppHandle,
    cli_name: String,
    command: String,
    help_text: String,
) -> Result<ProviderConfig, String> {
    auto_configure_provider_exec(
        &app,
        BuildSetupPromptArgs {
            cli_name,
            command,
            help_text,
        },
    )
    .await
}

#[tauri::command]
pub async fn start_provider_login(
    app: AppHandle,
    id: String,
    flow_id: Option<String>,
    api_key: Option<String>,
) -> Result<ProviderLoginState, String> {
    start_provider_login_exec(&app, StartProviderLoginArgs { id, flow_id, api_key }).await
}

#[tauri::command]
pub fn get_provider_login_state(
    app: AppHandle,
    id: String,
) -> Result<Option<ProviderLoginState>, String> {
    get_provider_login_state_exec(&app, ProviderIdArgs { id })
}

#[tauri::command]
pub async fn submit_provider_login_code(
    app: AppHandle,
    id: String,
    code: String,
) -> Result<ProviderLoginState, String> {
    submit_provider_login_code_exec(&app, SubmitProviderLoginCodeArgs { id, code }).await
}

#[tauri::command]
pub fn cancel_provider_login(app: AppHandle, id: String) -> Result<ProviderLoginState, String> {
    cancel_provider_login_exec(&app, ProviderIdArgs { id })
}

#[tauri::command]
pub async fn logout_provider(app: AppHandle, id: String) -> Result<ProviderLogoutResult, String> {
    logout_provider_exec(&app, ProviderIdArgs { id }).await
}

#[tauri::command]
pub fn list_provider_env(app: AppHandle, id: String) -> Result<Vec<ProviderEnvVarView>, String> {
    list_provider_env_exec(&app, ProviderIdArgs { id })
}

#[tauri::command]
pub fn set_provider_env(
    app: AppHandle,
    id: String,
    key: String,
    value: String,
    sensitive: bool,
) -> Result<ProviderEnvVarView, String> {
    set_provider_env_exec(
        &app,
        SetProviderEnvArgs {
            id,
            key,
            value,
            sensitive,
        },
    )
}

#[tauri::command]
pub fn delete_provider_env(app: AppHandle, id: String, key: String) -> Result<bool, String> {
    delete_provider_env_exec(&app, DeleteProviderEnvArgs { id, key })
}
