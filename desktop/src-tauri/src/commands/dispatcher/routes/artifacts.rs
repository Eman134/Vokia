use serde_json::Value;

use crate::commands::{artifact_versions, artifacts, prototype};

use super::CommandCall;
use super::super::dispatch::{DispatchError};
use super::super::response::{json_ok, json_result, parse_args};

pub(super) async fn run(call: CommandCall<'_>) -> Result<Value, DispatchError> {
    let CommandCall { app, caller: _, bound_project_id: _, name, arguments } = call;
    match name {
        "list_artifact_kinds" => json_ok(artifacts::list_artifact_kinds_exec()),
        "list_artifacts" => json_result(artifacts::list_artifacts_exec(app, parse_args(arguments)?)),
        "get_artifact" => json_result(artifacts::get_artifact_exec(app, parse_args(arguments)?)),
        "create_artifact" => json_result(artifacts::create_artifact_exec(app, parse_args(arguments)?)),
        "update_artifact" => json_result(artifacts::update_artifact_exec(app, parse_args(arguments)?)),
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
            json_result(prototype::prototype_edit_layers_exec(app, parse_args(arguments)?))
        }
        "prototype_put_frame" => {
            json_result(prototype::prototype_put_frame_exec(app, parse_args(arguments)?))
        }
        "prototype_delete_frame" => {
            json_result(prototype::prototype_delete_frame_exec(app, parse_args(arguments)?))
        }
        _ => Err(DispatchError::UnknownCommand(name.to_string())),
    }
}
