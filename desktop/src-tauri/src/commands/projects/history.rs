use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::shared::ProjectIdArgs;
use crate::commands::blocking::run_blocking;
use crate::db::{DbState, HistoryPage, HistoryScope, ThreadSummary};
use crate::events::VokiaEvent;
use crate::i18n::{self, locale_from_app, Locale};

const DEFAULT_HISTORY_PAGE_SIZE: usize = 80;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LoadHistoryPageArgs {
    pub project_id: i64,
    #[serde(default)]
    pub scope_kind: Option<String>,
    #[serde(default)]
    pub channel_id: Option<i64>,
    #[serde(default)]
    pub item_id: Option<String>,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub before_id: Option<i64>,
    #[serde(default)]
    pub limit: Option<usize>,
}

fn required(locale: Locale, key: &str) -> String {
    i18n::text(locale, key).to_string()
}

fn non_blank(value: Option<String>) -> Option<String> {
    value.filter(|s| !s.trim().is_empty())
}

fn history_scope(locale: Locale, args: &mut LoadHistoryPageArgs) -> Result<HistoryScope, String> {
    match args.scope_kind.as_deref() {
        Some("general") => Ok(HistoryScope::General),
        Some("channel") => args
            .channel_id
            .map(HistoryScope::Channel)
            .ok_or_else(|| required(locale, "commandsExt.projects.channelIdRequired")),
        Some("thread") => non_blank(args.item_id.take())
            .map(HistoryScope::Thread)
            .ok_or_else(|| required(locale, "commandsExt.projects.itemIdRequired")),
        Some("agent") => non_blank(args.agent.take())
            .map(HistoryScope::Agent)
            .ok_or_else(|| required(locale, "commandsExt.projects.agentRequired")),
        _ => Ok(HistoryScope::All),
    }
}

pub(crate) fn load_history_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<Vec<VokiaEvent>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.load_history(args.project_id)
        .map_err(|error| error.to_string())
}

pub(crate) fn load_history_page_exec(
    app: &AppHandle,
    mut args: LoadHistoryPageArgs,
) -> Result<HistoryPage, String> {
    let scope = history_scope(locale_from_app(app), &mut args)?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.load_history_page(
        args.project_id,
        &scope,
        args.before_id,
        args.limit.unwrap_or(DEFAULT_HISTORY_PAGE_SIZE),
    )
    .map_err(|error| error.to_string())
}

pub(crate) fn load_thread_summaries_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<Vec<ThreadSummary>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.load_thread_summaries(args.project_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn load_history(app: AppHandle, project_id: i64) -> Result<Vec<VokiaEvent>, String> {
    let worker = app.clone();
    run_blocking(&app, "commandsExt.projects.loadHistoryFailed", move || {
        load_history_exec(&worker, ProjectIdArgs { project_id })
    })
    .await
}

#[tauri::command]
pub async fn load_thread_summaries(
    app: AppHandle,
    project_id: i64,
) -> Result<Vec<ThreadSummary>, String> {
    let worker = app.clone();
    run_blocking(
        &app,
        "commandsExt.projects.summarizeThreadsFailed",
        move || load_thread_summaries_exec(&worker, ProjectIdArgs { project_id }),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn load_history_page(
    app: AppHandle,
    project_id: i64,
    scope_kind: Option<String>,
    channel_id: Option<i64>,
    item_id: Option<String>,
    agent: Option<String>,
    before_id: Option<i64>,
    limit: Option<usize>,
) -> Result<HistoryPage, String> {
    let args = LoadHistoryPageArgs {
        project_id,
        scope_kind,
        channel_id,
        item_id,
        agent,
        before_id,
        limit,
    };
    let worker = app.clone();
    run_blocking(
        &app,
        "commandsExt.projects.paginateHistoryFailed",
        move || load_history_page_exec(&worker, args),
    )
    .await
}
