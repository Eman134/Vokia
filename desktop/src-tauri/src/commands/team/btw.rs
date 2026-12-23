use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::db::DbState;
use crate::events::Speaker;
use crate::i18n::{self, locale_from_app, Locale};
use crate::orchestrator;
use crate::state::AppState;

const BTW_COMMAND: &str = "/btw";

const BTW_MEMORY_BUDGET: usize = 1400;

const BTW_CONTEXT_MESSAGES: usize = 6;

const BTW_SNIPPET_CHARS: usize = 180;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AskBtwArgs {
    #[serde(default)]
    pub project_id: Option<i64>,
    #[serde(default)]
    pub agent: Option<Agent>,
    #[serde(default)]
    pub item_id: Option<String>,
    pub question: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AskBtwResponse {
    pub agent: Agent,
    pub answer: String,
}

fn btw_prompt(locale: Locale, context_block: &str, question: &str) -> String {
    if context_block.is_empty() {
        return question.to_string();
    }
    format!(
        "{context_block}\n\n{}\n{question}",
        i18n::text(locale, "btw.question")
    )
}

pub(crate) async fn ask_btw_exec(
    app: &AppHandle,
    args: AskBtwArgs,
) -> Result<AskBtwResponse, String> {
    let locale = locale_from_app(app);
    let question = args.question.trim();
    if question.is_empty() {
        return Err(i18n::text(locale, "btw.emptyQuestion").to_string());
    }
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|error| error.to_string())?;
    let target_agent = args.agent.unwrap_or_else(Agent::ember);
    let profile = team
        .profile(&target_agent)
        .or_else(|| team.profiles().iter().next())
        .cloned()
        .ok_or_else(|| i18n::text(locale, "btw.noAgent").to_string())?;
    let state = app.state::<AppState>();

    let item_id = args.item_id.as_deref().filter(|id| !id.trim().is_empty());
    let context_block = args
        .project_id
        .map(|pid| btw_context(app, locale, pid, item_id, profile.id.as_str(), Some(question)))
        .unwrap_or_default();

    let role = i18n::format(
        locale,
        "btw.role",
        &[
            ("name", profile.name.as_str()),
            ("role", profile.role.as_str()),
        ],
    );
    let prompt = btw_prompt(locale, &context_block, question);
    let reply = orchestrator::fallback::ask_with_fallback(
        app,
        &state,
        &profile.id,
        &profile,
        &prompt,
        &role,
    )
    .await
    .map_err(|error| error.to_string())?;
    let answer = reply.text.trim().to_string();

    if let (Some(pid), Some(item)) = (args.project_id, item_id) {
        record_btw_in_thread(app, pid, item, &profile.id, question, &answer)?;
    }

    Ok(AskBtwResponse {
        agent: profile.id,
        answer,
    })
}

pub(crate) fn btw_context(
    app: &AppHandle,
    locale: Locale,
    project_id: i64,
    item_id: Option<&str>,
    agent_id: &str,
    question: Option<&str>,
) -> String {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return String::new();
    };
    let memory = crate::commands::learning::build_compact_memory_context_for_query(
        db,
        project_id,
        item_id,
        Some(agent_id),
        question,
        BTW_MEMORY_BUDGET,
    );
    let (heading, messages) = match item_id {
        Some(item) => (
            "btw.taskConversation",
            db.list_item_messages(project_id, item, BTW_CONTEXT_MESSAGES),
        ),
        None => (
            "btw.recentConversation",
            db.list_messages_for_review(project_id, 0, BTW_CONTEXT_MESSAGES),
        ),
    };
    let conversation = messages
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let snippet: String = m
                .text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(BTW_SNIPPET_CHARS)
                .collect();
            format!("- {} -> {}: {snippet}", m.from_agent, m.to_agent)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut parts = Vec::new();
    if !memory.is_empty() {
        parts.push(memory);
    }
    if !conversation.is_empty() {
        parts.push(format!("{}\n{conversation}", i18n::text(locale, heading)));
    }
    parts.join("\n\n")
}

// A pergunta entra com o prefixo /btw para se distinguir do pedido normal na thread; nada aqui aciona o fluxo de orquestração.
fn record_btw_in_thread(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    agent: &Agent,
    question: &str,
    answer: &str,
) -> Result<(), String> {
    let scope = || orchestrator::MessageScope {
        channel_id: None,
        item_id: Some(item_id),
    };
    orchestrator::emit_message(
        app,
        project_id,
        Speaker::User,
        Speaker::from(agent.clone()),
        &format!("{BTW_COMMAND} {question}"),
        scope(),
        None,
        None,
        None,
    )
    .map_err(|error| error.to_string())?;
    if answer.is_empty() {
        return Ok(());
    }
    orchestrator::emit_message(
        app,
        project_id,
        Speaker::from(agent.clone()),
        Speaker::User,
        answer,
        scope(),
        None,
        None,
        None,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn ask_btw(
    app: AppHandle,
    project_id: Option<i64>,
    agent: Option<Agent>,
    item_id: Option<String>,
    question: String,
) -> Result<AskBtwResponse, String> {
    ask_btw_exec(
        &app,
        AskBtwArgs {
            project_id,
            agent,
            item_id,
            question,
        },
    )
    .await
}
