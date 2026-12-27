use serde_json::Value;

use crate::commands::{mcp_connections, providers};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_ok, json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller, bound_project_id, origin, name, arguments } = call;
    match name {
        "list_mcp_catalog" => json_result(Ok::<_, String>(mcp_connections::list_mcp_catalog_exec())),
        "list_mcp_connections" => json_result(mcp_connections::list_mcp_connections_exec(app)),
        "configure_connector" => json_result(
            mcp_connections::configure_connector_exec(
                app,
                caller.cloned(),
                bound_project_id,
                origin.and_then(|origin| origin.room_id.as_deref()),
                parse_args(arguments)?,
            )
            .await,
        ),
        "list_providers" => json_result(providers::list_providers_exec(app)),
        "check_provider_status" => {
            json_result(providers::check_provider_status_exec(app, parse_args(arguments)?))
        }
        "get_active_llm" => json_result(providers::get_active_llm_exec(app)),
        "set_active_llm" => {
            json_result(providers::set_active_llm_exec(app, parse_args(arguments)?).await)
        }
        "set_provider_enabled" => {
            json_result(providers::set_provider_enabled_exec(app, parse_args(arguments)?))
        }
        "save_provider" => json_result(providers::save_provider_exec(app, parse_args(arguments)?).await),
        "delete_provider" => {
            json_result(providers::delete_provider_exec(app, parse_args(arguments)?))
        }
        "discover_provider_models" => {
            json_result(providers::discover_provider_models_exec(app, parse_args(arguments)?).await)
        }
        "list_provider_commands" => {
            json_result(providers::list_provider_commands_exec(app, parse_args(arguments)?).await)
        }
        "inspect_cli" => json_result(providers::inspect_cli_exec(app, parse_args(arguments)?).await),
        "build_setup_prompt" => json_ok(providers::build_setup_prompt_exec(app, parse_args(arguments)?)),
        "prepare_provider_setup" => {
            json_result(providers::prepare_provider_setup_exec(app, parse_args(arguments)?).await)
        }
        "read_provider_setup" => json_result(providers::read_provider_setup_exec(app, parse_args(arguments)?)),
        "test_provider_config" => {
            json_result(providers::test_provider_config_exec(app, parse_args(arguments)?).await)
        }
        "auto_configure_provider" => {
            json_result(providers::auto_configure_provider_exec(app, parse_args(arguments)?).await)
        }
        "start_provider_login" => {
            json_result(providers::start_provider_login_exec(app, parse_args(arguments)?).await)
        }
        "get_provider_login_state" => {
            json_result(providers::get_provider_login_state_exec(app, parse_args(arguments)?))
        }
        "submit_provider_login_code" => {
            json_result(providers::submit_provider_login_code_exec(app, parse_args(arguments)?).await)
        }
        "cancel_provider_login" => {
            json_result(providers::cancel_provider_login_exec(app, parse_args(arguments)?))
        }
        "logout_provider" => {
            json_result(providers::logout_provider_exec(app, parse_args(arguments)?).await)
        }
        "list_provider_env" => {
            json_result(providers::list_provider_env_exec(app, parse_args(arguments)?))
        }
        "set_provider_env" => {
            json_result(providers::set_provider_env_exec(app, parse_args(arguments)?))
        }
        "delete_provider_env" => {
            json_result(providers::delete_provider_env_exec(app, parse_args(arguments)?))
        }
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
