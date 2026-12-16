use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::commands::blocking::run_blocking;
use crate::db::{DbState, OrchEventRecord};

const DEFAULT_EVENTS_LIMIT: usize = 50;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListOrchEventsArgs {
    pub project_id: i64,
    #[serde(default)]
    pub item_id: Option<String>,
    #[serde(default)]
    pub before_id: Option<i64>,
    #[serde(default)]
    pub limit: Option<usize>,
}

pub(crate) fn list_orch_events_exec(
    app: &AppHandle,
    args: ListOrchEventsArgs,
) -> Result<Vec<OrchEventRecord>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_orch_events(
        args.project_id,
        args.item_id.as_deref(),
        args.before_id,
        args.limit.unwrap_or(DEFAULT_EVENTS_LIMIT),
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn list_orch_events(
    app: AppHandle,
    project_id: i64,
    item_id: Option<String>,
    before_id: Option<i64>,
    limit: Option<usize>,
) -> Result<Vec<OrchEventRecord>, String> {
    let args = ListOrchEventsArgs {
        project_id,
        item_id,
        before_id,
        limit,
    };
    let worker = app.clone();
    run_blocking(&app, "commandsExt.delivery.listEventsFailed", move || {
        list_orch_events_exec(&worker, args)
    })
    .await
}
