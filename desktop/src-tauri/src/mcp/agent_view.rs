// A interface usa as respostas inteiras dos comandos; o agente paga cada byte delas em todas as chamadas seguintes,
// então recebe só o que usa.
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::agents::{AgentError, AgentRegistry};

const LIST_AGENTS_COMMAND: &str = "list_agents";
const AGENT_ARGUMENT: &str = "agent";
const PROTOTYPE_PREFIX: &str = "prototype_";
const AGENT_SUMMARY_FIELDS: [&str; 6] = ["id", "name", "role", "title", "cli", "model"];
const PRESET_FIELDS: [&str; 5] = ["id", "models", "defaultModel", "tiers", "effort"];
const FRAME_INDEX_FIELDS: [&str; 7] = ["id", "title", "width", "height", "x", "y", "revision"];

pub(super) fn project(
    app: &AppHandle,
    project_id: i64,
    command: &str,
    arguments: &Value,
    mut value: Value,
) -> Result<Value, String> {
    if command == LIST_AGENTS_COMMAND {
        return roster(app, arguments, value);
    }
    if command.starts_with(PROTOTYPE_PREFIX) {
        index_written_frames(&mut value);
    }
    keep_project_stages(&mut value, project_id);
    Ok(value)
}

// Sem `agent`, só o bastante para escolher alguém; o perfil inteiro, necessário para editar, vem um de cada vez.
fn roster(app: &AppHandle, arguments: &Value, listing: Value) -> Result<Value, String> {
    let Some(requested) = arguments.get(AGENT_ARGUMENT).and_then(Value::as_str) else {
        let agents: Vec<Value> = items(&listing, "agents").map(|agent| pick(agent, &AGENT_SUMMARY_FIELDS)).collect();
        return Ok(json!({ "agents": agents }));
    };
    let locale = crate::i18n::locale_from_app(app);
    let team = app.state::<AgentRegistry>().team().map_err(|error| error.to_string())?;
    let id = team
        .named(requested)
        .ok_or_else(|| AgentError::UnknownAgent(requested.to_string()).display(locale))?;
    let agents: Vec<&Value> = items(&listing, "agents").filter(|agent| agent["id"] == id.as_str()).collect();
    // O agente sem `cli` próprio segue o LLM padrão; para trocá-lo é preciso ver as opções.
    let presets: Vec<Value> = items(&listing, "presets")
        .filter(|preset| preset["enabled"] == true)
        .map(|preset| pick(preset, &PRESET_FIELDS))
        .collect();
    Ok(json!({ "agents": agents, "presets": presets }))
}

// Quem escreveu um frame já conhece o conteúdo: devolver o documento reenviaria o HTML de todas as telas.
fn index_written_frames(value: &mut Value) {
    let Some(object) = value.as_object_mut() else {
        return;
    };
    let Some(document) = object
        .get("body")
        .and_then(Value::as_str)
        .and_then(|body| serde_json::from_str::<Value>(body).ok())
    else {
        return;
    };
    let frames: Vec<Value> = items(&document, "frames").map(|frame| pick(frame, &FRAME_INDEX_FIELDS)).collect();
    object.remove("body");
    object.insert("frames".to_string(), Value::Array(frames));
}

fn keep_project_stages(value: &mut Value, project_id: i64) {
    if project_id <= 0 {
        return;
    }
    if let Some(stages) = value.get_mut("taskStages").and_then(Value::as_array_mut) {
        stages.retain(|stage| stage["projectId"] == project_id);
    }
}

fn items<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value.get(key).and_then(Value::as_array).into_iter().flatten()
}

fn pick(source: &Value, fields: &[&str]) -> Value {
    fields
        .iter()
        .filter_map(|field| source.get(*field).map(|value| (field.to_string(), value.clone())))
        .collect::<serde_json::Map<_, _>>()
        .into()
}
