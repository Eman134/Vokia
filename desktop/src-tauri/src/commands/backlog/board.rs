use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::db::DbState;
use crate::orchestrator::{self};

use super::items::notify_backlog_changed;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoveBacklogItemArgs {
    pub project_id: i64,
    pub id: String,
    pub column: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReorderBacklogColumnArgs {
    pub project_id: i64,
    pub column: String,
    pub item_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetItemPriorityArgs {
    pub project_id: i64,
    pub item_id: String,
    pub priority: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetItemEffortArgs {
    pub project_id: i64,
    pub item_id: String,
    pub effort: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetItemExecutionStyleArgs {
    pub project_id: i64,
    pub item_id: String,
    pub execution_style: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BacklogLabelArgs {
    pub project_id: i64,
    pub item_id: String,
    pub label: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetBacklogResponsibleArgs {
    pub project_id: i64,
    pub item_id: String,
    pub agent: Agent,
}

pub(crate) fn move_backlog_item_exec(
    app: &AppHandle,
    caller: Option<&Agent>,
    args: MoveBacklogItemArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    if caller.is_some() {
        db.ensure_agent_can_move(args.project_id, &args.id, &args.column)
            .map_err(|error| error.to_string())?;
    }
    let stage = db
        .move_backlog_item(args.project_id, &args.id, &args.column)
        .map_err(|error| error.to_string())?;
    if args.column.eq_ignore_ascii_case("done") {
        orchestrator::schedule_done_cleanup(app, args.project_id, &args.id);
    }
    notify_backlog_changed(app, args.project_id);
    if let Some(stage_id) = stage {
        let _ = orchestrator::publish_plan_stage_change(app, args.project_id, &stage_id);
    }
    Ok(())
}

pub(crate) fn reorder_backlog_column_exec(
    app: &AppHandle,
    args: ReorderBacklogColumnArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.reorder_column_items(args.project_id, &args.column, &args.item_ids)
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) fn set_item_priority_exec(
    app: &AppHandle,
    args: SetItemPriorityArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.set_item_priority(args.project_id, &args.item_id, &args.priority)
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) fn set_item_effort_exec(app: &AppHandle, args: SetItemEffortArgs) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.set_item_effort(args.project_id, &args.item_id, args.effort)
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) fn set_item_execution_style_exec(
    app: &AppHandle,
    args: SetItemExecutionStyleArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.set_item_execution_style(
        args.project_id,
        &args.item_id,
        args.execution_style.as_deref(),
    )
    .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) fn add_backlog_label_exec(
    app: &AppHandle,
    args: BacklogLabelArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.add_backlog_label(args.project_id, &args.item_id, &args.label)
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) fn remove_backlog_label_exec(
    app: &AppHandle,
    args: BacklogLabelArgs,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.remove_backlog_label(args.project_id, &args.item_id, &args.label)
        .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

pub(crate) fn set_backlog_responsible_exec(
    app: &AppHandle,
    args: SetBacklogResponsibleArgs,
    requester: Option<&Agent>,
) -> Result<(), String> {
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|error| error.to_string())?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.set_backlog_responsible(
        args.project_id,
        &args.item_id,
        &args.agent,
        &team,
        requester,
    )
    .map_err(|error| error.to_string())?;
    notify_backlog_changed(app, args.project_id);
    Ok(())
}

#[tauri::command]
pub fn move_backlog_item(
    app: AppHandle,
    project_id: i64,
    id: String,
    column: String,
) -> Result<(), String> {
    move_backlog_item_exec(
        &app,
        None,
        MoveBacklogItemArgs {
            project_id,
            id,
            column,
        },
    )
}

#[tauri::command]
pub fn reorder_backlog_column(
    app: AppHandle,
    project_id: i64,
    column: String,
    item_ids: Vec<String>,
) -> Result<(), String> {
    reorder_backlog_column_exec(
        &app,
        ReorderBacklogColumnArgs {
            project_id,
            column,
            item_ids,
        },
    )
}

#[tauri::command]
pub fn set_item_priority(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    priority: String,
) -> Result<(), String> {
    set_item_priority_exec(
        &app,
        SetItemPriorityArgs {
            project_id,
            item_id,
            priority,
        },
    )
}

#[tauri::command]
pub fn set_item_effort(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    effort: Option<i64>,
) -> Result<(), String> {
    set_item_effort_exec(
        &app,
        SetItemEffortArgs {
            project_id,
            item_id,
            effort,
        },
    )
}

#[tauri::command]
pub fn set_item_execution_style(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    execution_style: Option<String>,
) -> Result<(), String> {
    set_item_execution_style_exec(
        &app,
        SetItemExecutionStyleArgs {
            project_id,
            item_id,
            execution_style,
        },
    )
}

#[tauri::command]
pub fn add_backlog_label(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    label: String,
) -> Result<(), String> {
    add_backlog_label_exec(
        &app,
        BacklogLabelArgs {
            project_id,
            item_id,
            label,
        },
    )
}

#[tauri::command]
pub fn remove_backlog_label(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    label: String,
) -> Result<(), String> {
    remove_backlog_label_exec(
        &app,
        BacklogLabelArgs {
            project_id,
            item_id,
            label,
        },
    )
}

#[tauri::command]
pub fn set_backlog_responsible(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    agent: Agent,
) -> Result<(), String> {
    set_backlog_responsible_exec(
        &app,
        SetBacklogResponsibleArgs {
            project_id,
            item_id,
            agent,
        },
        None,
    )
}
