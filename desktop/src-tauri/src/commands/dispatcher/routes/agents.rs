use serde_json::Value;

use crate::commands::{agent_sections, agents};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_ok, json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "list_agents" => json_result(agents::list_agents_exec(app)),
        "get_agent_sections" => json_result(agent_sections::get_agent_sections_exec(app)),
        "save_agent_sections" => {
            json_result(agent_sections::save_agent_sections_exec(app, parse_args(arguments)?))
        }
        "assign_agent_section" => {
            json_result(agent_sections::assign_agent_section_exec(app, parse_args(arguments)?))
        }
        "available_providers" => json_ok(agents::available_providers_exec(app)),
        "create_agent" => json_result(agents::create_agent_exec(app, parse_args(arguments)?)),
        "update_agent" => json_result(agents::update_agent_exec(app, parse_args(arguments)?).await),
        "delete_agent" => json_result(agents::delete_agent_exec(app, parse_args(arguments)?).await),
        "set_agent_instructions" => {
            json_result(agents::set_agent_instructions_exec(app, parse_args(arguments)?).await)
        }
        "list_temporary_overrides" => json_ok(agents::list_temporary_overrides_exec(app)),
        "set_temporary_override" => {
            json_result(agents::set_temporary_override_exec(app, parse_args(arguments)?).await)
        }
        "clear_temporary_override" => {
            json_result(agents::clear_temporary_override_exec(app, parse_args(arguments)?).await)
        }
        "clear_all_temporary_overrides" => {
            json_result(agents::clear_all_temporary_overrides_exec(app).await)
        }
        "update_builtin_llm" => {
            json_result(agents::update_builtin_llm_exec(app, parse_args(arguments)?).await)
        }
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
