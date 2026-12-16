use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};

use super::artifacts::{ArtifactArgs, CriterionArgs, SavePlanArgs};
use super::backlog::{
    CreateArgs, ItemArgs, LabelArgs, ListArgs, MoveArgs, ReadArgs, ResponsibleArgs,
    SubmitForReviewArgs, UpdateArgs,
};
use super::coordination::{
    CommandsListArgs, DecisionArgs, DelegateArgs, PostChannelArgs, ProposalArgs, ReportProblemArgs,
    SetVariableArgs,
};
use super::shell::ShellArgs;
use super::*;

type Decode = fn(&Value) -> Result<String, String>;

fn decode<T: DeserializeOwned + std::fmt::Debug>(arguments: &Value) -> Result<String, String> {
    serde_json::from_value::<T>(arguments.clone())
        .map(|args| format!("{args:?}"))
        .map_err(|error| error.to_string())
}

// firecrawl e app_command_call têm `arguments` livre e são repassados ao dispatcher, que valida por conta própria.
const FORWARDED_TOOLS: &[&str] = &[FIRECRAWL, APP_COMMAND_CALL];

fn decoder_of(tool: &str) -> Option<Decode> {
    Some(match tool {
        LIST_BACKLOG => decode::<ListArgs>,
        READ_CARD => decode::<ReadArgs>,
        CREATE_CARD => decode::<CreateArgs>,
        MOVE_CARD => decode::<MoveArgs>,
        UPDATE_CARD => decode::<UpdateArgs>,
        BACKLOG_ADD_LABEL | BACKLOG_REMOVE_LABEL => decode::<LabelArgs>,
        BACKLOG_SET_RESPONSIBLE => decode::<ResponsibleArgs>,
        SUBMIT_FOR_REVIEW => decode::<SubmitForReviewArgs>,
        BACKLOG_ARCHIVE_ITEM | BACKLOG_RESTORE_ITEM | BACKLOG_DELETE_ITEM => decode::<ItemArgs>,
        REQUEST_DECISION => decode::<DecisionArgs>,
        PROPOSE_REQUEST => decode::<ProposalArgs>,
        DELEGATE => decode::<DelegateArgs>,
        SET_VARIABLE => decode::<SetVariableArgs>,
        SAVE_ITEM_PLAN => decode::<SavePlanArgs>,
        ARTIFACT_SET_CRITERION => decode::<CriterionArgs>,
        ARTIFACT => decode::<ArtifactArgs>,
        POST_CHANNEL_MESSAGE => decode::<PostChannelArgs>,
        REPORT_PROBLEM => decode::<ReportProblemArgs>,
        MEMORY_GRAPH_QUERY => decode::<McpMemoryQueryArgs>,
        MEMORY_GRAPH_SAVE => decode::<McpMemorySaveArgs>,
        APP_COMMANDS_LIST => decode::<CommandsListArgs>,
        SHELL => decode::<ShellArgs>,
        _ => return None,
    })
}

// Valor válido e diferente do default de cada tipo, para que um campo consumido mude a struct.
fn sample(schema: &Value) -> Value {
    if let Some(first) = schema["enum"].as_array().and_then(|values| values.first()) {
        return first.clone();
    }
    let kind = match &schema["type"] {
        Value::Array(kinds) => kinds[0].as_str().unwrap_or_default(),
        other => other.as_str().unwrap_or_default(),
    };
    match kind {
        "string" => json!("x"),
        "integer" => schema["minimum"]
            .as_i64()
            .map_or(json!(7), |minimum| json!(minimum)),
        "boolean" => json!(true),
        "array" => json!([sample(&schema["items"])]),
        "object" => Value::Object(
            schema["properties"]
                .as_object()
                .map(|properties| {
                    properties
                        .iter()
                        .map(|(key, property)| (key.clone(), sample(property)))
                        .collect()
                })
                .unwrap_or_default(),
        ),
        other => panic!("tipo de schema sem amostra: {other}"),
    }
}

fn without(arguments: &Map<String, Value>, field: &str) -> Value {
    let mut copy = arguments.clone();
    copy.remove(field);
    Value::Object(copy)
}

#[test]
fn todo_campo_do_schema_publicado_e_consumido_pela_struct_da_tool() {
    let mut problems = Vec::new();
    for definition in definitions(crate::i18n::Locale::PtBr) {
        let tool = definition["name"].as_str().expect("nome").to_string();
        let properties = definition["inputSchema"]["properties"]
            .as_object()
            .expect("properties");
        if properties.is_empty() || FORWARDED_TOOLS.contains(&tool.as_str()) {
            continue;
        }
        let Some(decode) = decoder_of(&tool) else {
            problems.push(format!("{tool}: sem struct mapeada neste teste"));
            continue;
        };
        let required: Vec<&str> = definition["inputSchema"]["required"]
            .as_array()
            .expect("required")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        for field in &required {
            if !properties.contains_key(*field) {
                problems.push(format!("{tool}: required `{field}` não está em properties"));
            }
        }
        let full: Map<String, Value> = properties
            .iter()
            .map(|(key, property)| (key.clone(), sample(property)))
            .collect();
        let decoded_full = match decode(&Value::Object(full.clone())) {
            Ok(text) => text,
            Err(error) => {
                problems.push(format!(
                    "{tool}: schema completo não desserializa ({error})"
                ));
                continue;
            }
        };
        let minimal: Map<String, Value> = full
            .iter()
            .filter(|(key, _)| required.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        if let Err(error) = decode(&Value::Object(minimal)) {
            problems.push(format!(
                "{tool}: só os campos required não bastam ({error})"
            ));
        }
        for field in properties.keys() {
            let outcome = decode(&without(&full, field));
            match (required.contains(&field.as_str()), outcome) {
                (true, Ok(_)) => problems.push(format!(
                    "{tool}: `{field}` é required no schema mas opcional na struct"
                )),
                (false, Err(error)) => problems.push(format!(
                    "{tool}: `{field}` é opcional no schema mas obrigatório na struct ({error})"
                )),
                (false, Ok(text)) if text == decoded_full => problems.push(format!(
                    "{tool}: `{field}` é publicado no schema mas ignorado pela struct"
                )),
                _ => {}
            }
        }
    }
    assert!(
        problems.is_empty(),
        "schemas divergentes:\n{}",
        problems.join("\n")
    );
}

#[test]
fn parse_errors_follow_the_requested_locale() {
    let wrong_type = json!({ "column": 5 });
    let en = parse::<ListArgs>(crate::i18n::Locale::EnUs, LIST_BACKLOG, &wrong_type).unwrap_err();
    assert!(en.starts_with("Invalid arguments for list_backlog"), "{en}");
    assert!(en.contains("received integer, expected string"), "{en}");
    let pt = parse::<ListArgs>(crate::i18n::Locale::PtBr, LIST_BACKLOG, &wrong_type).unwrap_err();
    assert!(pt.starts_with("Argumentos inválidos para list_backlog"), "{pt}");
    assert!(pt.contains("recebeu integer, esperado string"), "{pt}");
}
