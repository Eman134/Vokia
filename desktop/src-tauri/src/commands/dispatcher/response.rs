use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::projects::ProjectError;

use super::dispatch::DispatchError;

pub(super) fn parse_args<T: DeserializeOwned>(arguments: Value) -> Result<T, DispatchError> {
    let normalized = if arguments.is_null() {
        json!({})
    } else {
        arguments
    };
    serde_json::from_value(normalized).map_err(DispatchError::Parse)
}

pub(super) fn json_ok<T: Serialize>(value: T) -> Result<Value, DispatchError> {
    serde_json::to_value(value).map_err(|error| DispatchError::Message(error.to_string()))
}

pub(super) fn json_result<T: Serialize, E: ToString>(result: Result<T, E>) -> Result<Value, DispatchError> {
    result
        .map_err(|error| DispatchError::Message(error.to_string()))
        .and_then(json_ok)
}

pub(super) fn json_project_result<T: Serialize>(result: Result<T, ProjectError>) -> Result<Value, DispatchError> {
    json_result(result.map_err(|error| error.message().to_string()))
}
