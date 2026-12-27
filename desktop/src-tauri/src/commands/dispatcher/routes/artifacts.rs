use serde_json::{json, Value};

use crate::events::Agent;

use crate::commands::{artifact_versions, artifacts, prototype};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_ok, json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller, bound_project_id: _, name, arguments, .. } = call;
    match name {
        "list_artifact_kinds" => json_ok(artifacts::list_artifact_kinds_exec()),
        "list_artifacts" => json_result(artifacts::list_artifacts_exec(app, parse_args(arguments)?)),
        "get_artifact" => json_result(artifacts::get_artifact_exec(app, parse_args(arguments)?)),
        "create_artifact" => json_result(artifacts::create_artifact_exec(app, parse_args(arguments)?)),
        "update_artifact" => json_result(artifacts::update_artifact_exec(app, parse_args(arguments)?)),
        "import_artifact_link" => {
            json_result(artifacts::import_artifact_link_exec(app, parse_args(with_author(arguments, caller))?).await)
        }
        "refresh_artifact_link" => {
            json_result(artifacts::refresh_artifact_link_exec(app, parse_args(arguments)?).await)
        }
        "get_artifact_triage_access" => json_result(artifacts::get_artifact_triage_access_exec(app)),
        "triage_artifact" => json_result(artifacts::triage_artifact_exec(app, parse_args(arguments)?).await),
        "delete_artifact" => json_result(artifacts::delete_artifact_exec(app, parse_args(arguments)?)),
        "set_artifact_check" => {
            json_result(artifacts::set_artifact_check_exec(app, parse_args(arguments)?))
        }
        "update_item_plan" => {
            json_result(artifacts::update_item_plan_exec(app, parse_args(arguments)?))
        }
        "import_plan" => json_result(artifacts::import_plan_exec(app, parse_args(arguments)?)),
        "set_artifact_criterion" => {
            json_result(artifacts::set_artifact_criterion_exec(app, parse_args(arguments)?))
        }
        "list_artifact_groups" => {
            json_result(artifacts::list_artifact_groups_exec(app, parse_args(arguments)?))
        }
        "create_artifact_group" => {
            json_result(artifacts::create_artifact_group_exec(app, parse_args(arguments)?))
        }
        "update_artifact_group" => {
            json_result(artifacts::update_artifact_group_exec(app, parse_args(arguments)?))
        }
        "delete_artifact_group" => {
            json_result(artifacts::delete_artifact_group_exec(app, parse_args(arguments)?))
        }
        "assign_artifacts_group" => {
            json_result(artifacts::assign_artifacts_group_exec(app, parse_args(arguments)?))
        }
        "list_artifact_versions" => {
            json_result(artifact_versions::list_artifact_versions_exec(app, parse_args(arguments)?))
        }
        "save_artifact_version" => {
            json_result(artifact_versions::save_artifact_version_exec(app, parse_args(arguments)?))
        }
        "restore_artifact_version" => {
            json_result(artifact_versions::restore_artifact_version_exec(app, parse_args(arguments)?))
        }
        "duplicate_artifact" => {
            json_result(artifact_versions::duplicate_artifact_exec(app, parse_args(arguments)?))
        }
        "prototype_read_layers" => {
            json_result(prototype::prototype_read_layers_exec(app, parse_args(arguments)?))
        }
        "prototype_find_layers" => {
            json_result(prototype::prototype_find_layers_exec(app, parse_args(arguments)?))
        }
        "prototype_edit_layers" => {
            json_result(prototype::prototype_edit_layers_exec(app, parse_args(with_author(arguments, caller))?))
        }
        "prototype_put_frame" => {
            json_result(prototype::prototype_put_frame_exec(app, parse_args(with_author(arguments, caller))?))
        }
        "prototype_patch_frame" => {
            json_result(prototype::prototype_patch_frame_exec(app, parse_args(with_author(arguments, caller))?))
        }
        "prototype_undo_turn" => {
            json_result(prototype::prototype_undo_turn_exec(app, parse_args(with_agent(arguments, caller))?))
        }
        "prototype_turns" => json_result(prototype::prototype_turns_exec(app, parse_args(arguments)?)),
        "prototype_comment" => {
            json_result(prototype::prototype_comment_exec(app, parse_args(with_author(arguments, caller))?))
        }
        "prototype_put_asset" => {
            json_result(prototype::prototype_put_asset_exec(app, parse_args(arguments)?))
        }
        "prototype_export" => {
            let mut parsed: prototype::PrototypeExportArgs = parse_args(arguments)?;
            parsed.contain_in_project = caller.is_some();
            json_result(prototype::prototype_export_exec(app, parsed))
        }
        "prototype_export_zip" => {
            let mut parsed: prototype::PrototypeExportZipArgs = parse_args(arguments)?;
            parsed.contain_in_project = caller.is_some();
            json_result(prototype::prototype_export_zip_exec(app, parsed))
        }
        "prototype_import_zip" => {
            let mut parsed: prototype::PrototypeImportZipArgs = parse_args(arguments)?;
            parsed.contain_in_project = caller.is_some();
            json_result(prototype::prototype_import_zip_exec(app, parsed))
        }
        "prototype_inspect_frame" => {
            json_result(prototype::prototype_inspect_frame_exec(app, parse_args(arguments)?).await)
        }
        "prototype_submit_inspection" => {
            json_result(prototype::prototype_submit_inspection_exec(app, parse_args(arguments)?))
        }
        "prototype_delete_frame" => {
            json_result(prototype::prototype_delete_frame_exec(app, parse_args(arguments)?))
        }
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}

// O agente que chama assina a gravação: é ele que a tela mostra como cursor e que "desfazer turno" reverte.
fn with_caller_field(mut arguments: Value, caller: Option<&Agent>, field: &str) -> Value {
    if let (Some(agent), Some(obj)) = (caller, arguments.as_object_mut()) {
        obj.entry(field.to_string()).or_insert_with(|| json!(agent.as_str()));
    }
    arguments
}

fn with_author(arguments: Value, caller: Option<&Agent>) -> Value {
    with_caller_field(arguments, caller, "author")
}

fn with_agent(arguments: Value, caller: Option<&Agent>) -> Value {
    with_caller_field(arguments, caller, "agent")
}
