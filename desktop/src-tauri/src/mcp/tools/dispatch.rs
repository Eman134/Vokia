use super::super::registry::Binding;
use super::artifacts::{artifact, save_item_plan, set_artifact_criterion};
use super::backlog::{
    add_backlog_label, archive_backlog_item, create_card, delete_backlog_item, list_backlog,
    move_card, read_card, remove_backlog_label, restore_backlog_item, set_backlog_responsible,
    submit_for_review, update_card,
};
use super::coordination::{
    app_commands_list, delegate, get_variables, list_movements,
    post_channel_message, propose_request, report_problem, request_decision, set_variable,
};
use super::memory_args::{McpMemoryQueryArgs, McpMemorySaveArgs};
use super::names::{
    APP_COMMANDS_LIST, ARTIFACT, ARTIFACT_SET_CRITERION, BACKLOG_ADD_LABEL, BACKLOG_ARCHIVE_ITEM,
    BACKLOG_DELETE_ITEM, BACKLOG_REMOVE_LABEL, BACKLOG_RESTORE_ITEM, BACKLOG_SET_RESPONSIBLE,
    CREATE_CARD, DELEGATE, GET_VARIABLES, LIST_BACKLOG,
    LIST_MOVEMENTS, MEMORY_GRAPH_QUERY, MEMORY_GRAPH_SAVE, MOVE_CARD, POST_CHANNEL_MESSAGE,
    PROPOSE_REQUEST, READ_CARD, REPORT_PROBLEM, REQUEST_DECISION, SAVE_ITEM_PLAN, SET_VARIABLE,
    SUBMIT_FOR_REVIEW, UPDATE_CARD,
};
use super::schema::parse;
use super::texts::to_json;
use std::borrow::Cow;
use crate::db::DbState;
use crate::i18n::locale_from_app;
use serde_json::json;
use serde_json::Value;
use tauri::{AppHandle, Manager};

const CARD_ID_TOOLS: &[&str] = &[READ_CARD, MOVE_CARD, UPDATE_CARD];

const PROJECT_FREE_TOOLS: &[&str] = &[
    DELEGATE,
    REQUEST_DECISION,
    GET_VARIABLES,
    SET_VARIABLE,
    APP_COMMANDS_LIST,
];

fn requires_project(name: &str) -> bool {
    !PROJECT_FREE_TOOLS.contains(&name)
}

// O usuário vê o id público (MSG01) e o cita; as operações do banco usam o interno (T1).
fn with_card_id<'a>(app: &AppHandle, binding: &Binding, name: &str, arguments: &'a Value) -> Cow<'a, Value> {
    if binding.project_id <= 0 {
        return Cow::Borrowed(arguments);
    }
    let field = if CARD_ID_TOOLS.contains(&name) {
        "id"
    } else if name == MEMORY_GRAPH_SAVE {
        "card_id"
    } else {
        "item_id"
    };
    let Some(cited) = arguments.get(field).and_then(Value::as_str) else {
        return Cow::Borrowed(arguments);
    };
    let state = app.state::<DbState>();
    let Some(card) = state
        .require()
        .ok()
        .and_then(|db| db.read_card(binding.project_id, cited).ok())
    else {
        return Cow::Borrowed(arguments);
    };
    if card.id == cited {
        return Cow::Borrowed(arguments);
    }
    let mut canonical = arguments.clone();
    canonical[field] = json!(card.id);
    Cow::Owned(canonical)
}

// None quando o nome não é uma ferramenta deste módulo.
pub fn call(app: &AppHandle, binding: &Binding, name: &str, arguments: &Value) -> Option<Value> {
    if !super::definitions::is_tool(name) {
        return None;
    }
    let locale = locale_from_app(app);
    if !binding.scope.allows(name) {
        let denied = crate::i18n::format(
            locale,
            "dispatcher.errors.workerCommandDenied",
            &[("command", name), ("domains", &super::names::WORKER_COMMAND_DOMAINS.join(", "))],
        );
        return Some(json!({
            "content": [{ "type": "text", "text": denied }],
            "structuredError": { "code": "permission_denied", "message": denied },
            "isError": true
        }));
    }
    if binding.project_id <= 0 && requires_project(name) {
        let message = crate::i18n::format(locale, "mcpResults.noProjectBound", &[("tool", name)]);
        return Some(result(&message, true));
    }
    let canonical = with_card_id(app, binding, name, arguments);
    let arguments = canonical.as_ref();
    let outcome = match name {
        LIST_BACKLOG => {
            parse(locale, name, arguments).and_then(|args| list_backlog(app, binding, args))
        }
        READ_CARD => parse(locale, name, arguments).and_then(|args| read_card(app, binding, args)),
        CREATE_CARD => {
            parse(locale, name, arguments).and_then(|args| create_card(app, binding, args))
        }
        MOVE_CARD => parse(locale, name, arguments).and_then(|args| move_card(app, binding, args)),
        SUBMIT_FOR_REVIEW => {
            parse(locale, name, arguments).and_then(|args| submit_for_review(app, binding, args))
        }
        UPDATE_CARD => {
            parse(locale, name, arguments).and_then(|args| update_card(app, binding, args))
        }
        BACKLOG_ADD_LABEL => {
            parse(locale, name, arguments).and_then(|args| add_backlog_label(app, binding, args))
        }
        BACKLOG_REMOVE_LABEL => {
            parse(locale, name, arguments).and_then(|args| remove_backlog_label(app, binding, args))
        }
        BACKLOG_SET_RESPONSIBLE => parse(locale, name, arguments)
            .and_then(|args| set_backlog_responsible(app, binding, args)),
        BACKLOG_ARCHIVE_ITEM => {
            parse(locale, name, arguments).and_then(|args| archive_backlog_item(app, binding, args))
        }
        BACKLOG_RESTORE_ITEM => {
            parse(locale, name, arguments).and_then(|args| restore_backlog_item(app, binding, args))
        }
        BACKLOG_DELETE_ITEM => {
            parse(locale, name, arguments).and_then(|args| delete_backlog_item(app, binding, args))
        }
        REQUEST_DECISION => {
            parse(locale, name, arguments).and_then(|args| request_decision(app, binding, args))
        }
        PROPOSE_REQUEST => {
            parse(locale, name, arguments).and_then(|args| propose_request(locale, binding, args))
        }
        DELEGATE => parse(locale, name, arguments).and_then(|args| delegate(app, binding, args)),
        GET_VARIABLES => get_variables(app, binding),
        SET_VARIABLE => {
            parse(locale, name, arguments).and_then(|args| set_variable(app, binding, args))
        }
        SAVE_ITEM_PLAN => {
            parse(locale, name, arguments).and_then(|args| save_item_plan(app, binding, args))
        }
        ARTIFACT_SET_CRITERION => parse(locale, name, arguments)
            .and_then(|args| set_artifact_criterion(app, binding, args)),
        ARTIFACT => parse(locale, name, arguments).and_then(|args| artifact(app, binding, args)),
        LIST_MOVEMENTS => list_movements(app, binding),
        POST_CHANNEL_MESSAGE => {
            parse(locale, name, arguments).and_then(|args| post_channel_message(app, binding, args))
        }
        REPORT_PROBLEM => {
            parse(locale, name, arguments).and_then(|args| report_problem(app, binding, args))
        }
        MEMORY_GRAPH_QUERY => {
            parse(locale, name, arguments).and_then(|args: McpMemoryQueryArgs| {
                let res = crate::commands::learning::memory_graph_query_exec(
                    app,
                    crate::commands::learning::MemoryGraphQueryArgs {
                        project_id: binding.project_id,
                        query: args.query,
                        limit: args.limit,
                        compact: false,
                        intent: args.intent,
                    },
                )?;
                to_json(
                    locale,
                    &serde_json::json!({ "compactContext": res.compact_context }),
                )
            })
        }
        MEMORY_GRAPH_SAVE => parse(locale, name, arguments).and_then(|args: McpMemorySaveArgs| {
            let res = crate::commands::learning::memory_graph_save_exec(
                app,
                crate::commands::learning::MemoryGraphSaveArgs {
                    project_id: binding.project_id,
                    fact: args.fact,
                    category: args.category,
                    files: args.files,
                    card_id: args.card_id,
                    author: Some(binding.agent.as_str().to_string()),
                    wing: None,
                    room: None,
                    supersede_id: None,
                    keywords: args.keywords,
                    relations: args.relations,
                },
            )?;
            if let Ok(value) = serde_json::to_value(&res) {
                if let Some(marker) = crate::commands::entity_card::memory_entity_card_from_json(&value) {
                    binding.slot.lock().confirmations.push(marker);
                }
            }
            to_json(locale, &res)
        }),
        APP_COMMANDS_LIST => {
            parse(locale, name, arguments).and_then(|args| app_commands_list(app, binding, args))
        }
        _ => return None,
    };
    Some(match outcome {
        Ok(text) => result(&text, false),
        Err(text) => result(&text, true),
    })
}

pub(super) fn result(text: &str, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}
