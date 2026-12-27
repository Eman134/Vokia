use std::collections::HashMap;

use chrono::{Local, NaiveDateTime};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{de::DeserializeOwned, Serialize};

use crate::agents::canonical_agent_id;
use crate::events::Agent;

use super::cards::{normalize_execution_style, normalize_public_id, normalized_description};
use super::constants::{ACTIVITY_TIME_FORMAT, BOARD_COLUMNS, CHILDREN_INCOMPLETE, DEFAULT_COLUMN, FALLBACK_ITEM_STATE, FALLBACK_ITEM_TYPE, ITEM_STATES, ITEM_TYPES, LINKED_PLAN, LINKED_PLAN_INCOMPLETE, ORIGINS, ORIGIN_USER, PROPOSED_PLAN};
use super::model::{BacklogItem, Children, ItemError, ItemPlanEntry, LinkedPlan};
use super::plans::validate_item;
use super::sql::{ITEM_COLUMNS, UPSERT_ITEM_SQL};
use super::super::error::DbError;

pub(in crate::db) fn ensure_project(conn: &Connection, project_id: i64) -> Result<(), DbError> {
    conn.query_row("SELECT 1 FROM projects WHERE id = ?1", [project_id], |_| {
        Ok(())
    })
    .optional()?
    .ok_or(DbError::ProjectNotFound(project_id))
}

pub(super) fn ensure_item(conn: &Connection, project_id: i64, item_id: &str) -> Result<(), DbError> {
    conn.query_row(
        "SELECT 1 FROM backlog_items WHERE project_id = ?1 AND id = ?2",
        params![project_id, item_id],
        |_| Ok(()),
    )
    .optional()?
    .ok_or_else(|| DbError::BacklogItemNotFound(item_id.to_string()))
}

pub(super) fn origin_from_row(row: &Row<'_>) -> rusqlite::Result<String> {
    let origin: String = row.get("origin")?;
    Ok(if ORIGINS.contains(&origin.as_str()) {
        origin
    } else {
        ORIGIN_USER.to_string()
    })
}

pub(super) fn to_json<T: Serialize>(item_id: &str, field: &str, value: &T) -> Result<String, DbError> {
    serde_json::to_string(value).map_err(|error| DbError::BacklogItemData {
        item_id: item_id.to_string(),
        reason: format!("{field}: {error}"),
    })
}

pub(super) fn json_column<T: DeserializeOwned>(
    row: &Row<'_>,
    column: &str,
    item_id: &str,
) -> Result<T, DbError> {
    let raw: String = row.get(column)?;
    serde_json::from_str(&raw).map_err(|error| DbError::BacklogItemData {
        item_id: item_id.to_string(),
        reason: format!("{column}: {error}"),
    })
}

pub(super) fn upsert_item(conn: &Connection, project_id: i64, item: &BacklogItem) -> Result<(), DbError> {
    let children = item.children.as_ref();
    conn.execute(
        UPSERT_ITEM_SQL,
        params![
            project_id,
            item.id,
            item.public_id.as_deref().and_then(normalize_public_id),
            item.title,
            item.kind,
            item.state,
            item.stage,
            item.triage_step,
            item.parent,
            item.feature,
            item.description,
            item.plan,
            item.who,
            item.by,
            item.is_new,
            item.column.as_deref().unwrap_or(DEFAULT_COLUMN),
            item.priority,
            item.estimate,
            item.effort,
            to_json(&item.id, "tags", &item.tags)?,
            to_json(&item.id, "tasks", &item.micro)?,
            to_json(&item.id, "criteria", &item.criteria)?,
            to_json(&item.id, "questions", &item.questions)?,
            to_json(&item.id, "links", &item.links)?,
            to_json(&item.id, "activity", &item.activity)?,
            children.map(|children| children.total),
            children.map(|children| children.done),
            item.origin,
            normalized_description(item.plan_note.as_deref()),
            item.sprint_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty()),
            item.closed_at,
            normalize_execution_style(&item.id, item.execution_style.as_deref())?,
        ],
    )?;
    Ok(())
}

pub(super) fn read_items(conn: &Connection, project_id: i64) -> Result<Vec<BacklogItem>, DbError> {
    let message_stats = read_project_event_stats(
        conn,
        "SELECT item_id, COUNT(*), MAX(created_at) FROM messages \
         WHERE project_id = ?1 AND item_id IS NOT NULL GROUP BY item_id",
        project_id,
    )?;
    let handoff_stats = read_project_event_stats(
        conn,
        "SELECT item_id, COUNT(*), MAX(created_at) FROM orch_handoffs \
         WHERE project_id = ?1 AND item_id IS NOT NULL GROUP BY item_id",
        project_id,
    )?;
    let mut statement = conn.prepare_cached(&format!(
        "SELECT {ITEM_COLUMNS} FROM backlog_items WHERE project_id = ?1 AND archived_at IS NULL ORDER BY position"
    ))?;
    let rows = statement.query_map([project_id], read_item)?;
    let mut items = rows.collect::<rusqlite::Result<Vec<BacklogItem>>>()?;
    for item in &mut items {
        let msg = message_stats.get(&item.id).copied().unwrap_or_default();
        let handoff = handoff_stats.get(&item.id).copied().unwrap_or_default();
        enrich_item_metrics(item, msg, handoff);
    }
    Ok(items)
}

pub(super) fn read_project_event_stats(
    conn: &Connection,
    sql: &str,
    project_id: i64,
) -> Result<HashMap<String, (u32, Option<i64>)>, DbError> {
    let mut stmt = conn.prepare_cached(sql)?;
    let rows = stmt.query_map([project_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            (row.get::<_, u32>(1)?, row.get::<_, Option<i64>>(2)?),
        ))
    })?;
    let mut stats = HashMap::new();
    for row in rows {
        let (item_id, entry) = row?;
        stats.insert(item_id, entry);
    }
    Ok(stats)
}

pub(super) fn read_single_event_stats(
    conn: &Connection,
    sql: &str,
    project_id: i64,
    item_id: &str,
) -> Result<(u32, Option<i64>), DbError> {
    conn.query_row(sql, params![project_id, item_id], |row| {
        Ok((row.get::<_, u32>(0)?, row.get::<_, Option<i64>>(1)?))
    })
    .map_err(DbError::from)
}

pub(super) fn enrich_item_metrics(
    item: &mut BacklogItem,
    msg_stats: (u32, Option<i64>),
    handoff_stats: (u32, Option<i64>),
) {
    let activity_count = u32::try_from(item.activity.len()).unwrap_or(u32::MAX);
    let question_count = u32::try_from(item.questions.len()).unwrap_or(u32::MAX);
    item.interaction_count = msg_stats
        .0
        .saturating_add(handoff_stats.0)
        .saturating_add(activity_count)
        .saturating_add(question_count);

    let activity_max_at = item
        .activity
        .iter()
        .filter_map(|entry| parse_activity_timestamp_ms(&entry.at))
        .max();
    item.last_activity_at = [
        item.last_activity_at,
        msg_stats.1,
        handoff_stats.1,
        activity_max_at,
    ]
    .into_iter()
    .flatten()
    .max();
}

pub(crate) fn parse_activity_timestamp_ms(raw: &str) -> Option<i64> {
    let naive = NaiveDateTime::parse_from_str(raw.trim(), ACTIVITY_TIME_FORMAT).ok()?;
    naive
        .and_local_timezone(Local)
        .earliest()
        .map(|dt| dt.timestamp_millis())
}

// Um item ilegível não derruba a lista: volta marcado com a causa, sem os campos que não deu para ler.
pub(super) fn read_item(row: &Row<'_>) -> rusqlite::Result<BacklogItem> {
    match item_from_row(row) {
        Ok(item) => Ok(item),
        Err(DbError::Sqlite(error)) => Err(error),
        Err(error) => broken_item_from_row(row, error),
    }
}

pub(super) fn broken_item_from_row(row: &Row<'_>, error: DbError) -> rusqlite::Result<BacklogItem> {
    let kind: String = row.get("type")?;
    let state: String = row.get("state")?;
    let column: String = row.get("column")?;
    Ok(BacklogItem {
        id: row.get("id")?,
        public_id: row.get("public_id").ok().flatten(),
        title: row.get("title")?,
        kind: if ITEM_TYPES.contains(&kind.as_str()) {
            kind
        } else {
            FALLBACK_ITEM_TYPE.to_string()
        },
        state: if ITEM_STATES.contains(&state.as_str()) {
            state
        } else {
            FALLBACK_ITEM_STATE.to_string()
        },
        stage: None,
        triage_step: None,
        parent: None,
        feature: None,
        tags: Vec::new(),
        description: None,
        plan: None,
        plan_note: row.get("plan_note")?,
        user_request: row.get("user_request").ok().flatten(),
        children: None,
        who: row.get("who")?,
        by: row.get("by")?,
        origin: origin_from_row(row)?,
        branch: row.get("branch")?,
        worktree_path: row.get("worktree_path")?,
        closed_by: row.get("closed_by")?,
        closed_at: row.get("closed_at").ok().flatten(),
        auto_attempts: row.get("auto_attempts")?,
        sprint_id: row.get("sprint_id").ok().flatten(),
        last_activity_at: row.get("cycle_started_at").ok().flatten(),
        interaction_count: 0,
        review_gate: row.get("review_gate").ok().unwrap_or(false),
        execution_style: row.get("execution_style").ok().flatten(),
        workspace_mode: row.get("workspace_mode").ok().flatten(),
        is_new: None,
        column: BOARD_COLUMNS.contains(&column.as_str()).then_some(column),
        priority: None,
        estimate: None,
        effort: None,
        questions: Vec::new(),
        micro: Vec::new(),
        criteria: Vec::new(),
        activity: Vec::new(),
        links: Vec::new(),
        error: Some(ItemError {
            reason: error.to_string(),
        }),
    })
}

pub(super) fn item_from_row(row: &Row<'_>) -> Result<BacklogItem, DbError> {
    let id: String = row.get("id")?;
    let children = match (
        row.get::<_, Option<u32>>("children_total")?,
        row.get::<_, Option<u32>>("children_done")?,
    ) {
        (Some(total), Some(done)) => Some(Children { total, done }),
        (None, None) => None,
        _ => {
            return Err(DbError::BacklogItemData {
                item_id: id.clone(),
                reason: CHILDREN_INCOMPLETE.to_string(),
            })
        }
    };
    let item = BacklogItem {
        public_id: row.get("public_id")?,
        title: row.get("title")?,
        kind: row.get("type")?,
        state: row.get("state")?,
        stage: row.get("stage")?,
        triage_step: row.get("triage_step")?,
        parent: row.get("parent")?,
        feature: row.get("feature")?,
        tags: json_column(row, "tags", &id)?,
        description: row.get("description")?,
        plan: row.get("plan")?,
        plan_note: row.get("plan_note")?,
        user_request: row.get("user_request")?,
        children,
        who: row.get("who")?,
        by: row.get("by")?,
        is_new: row.get("is_new")?,
        column: Some(row.get("column")?),
        priority: row.get("priority")?,
        estimate: row.get("estimate")?,
        effort: row.get("effort").ok().flatten(),
        questions: json_column(row, "questions", &id)?,
        micro: json_column(row, "tasks", &id)?,
        criteria: json_column(row, "criteria", &id)?,
        activity: json_column(row, "activity", &id)?,
        links: json_column(row, "links", &id)?,
        origin: row.get("origin")?,
        branch: row.get("branch")?,
        worktree_path: row.get("worktree_path")?,
        closed_by: row.get("closed_by")?,
        closed_at: row.get("closed_at")?,
        auto_attempts: row.get("auto_attempts")?,
        sprint_id: row.get("sprint_id")?,
        last_activity_at: row.get("cycle_started_at")?,
        interaction_count: 0,
        review_gate: row.get("review_gate")?,
        execution_style: row.get("execution_style").ok().flatten(),
        workspace_mode: row.get("workspace_mode").ok().flatten(),
        error: None,
        id,
    };
    validate_item(&item)?;
    Ok(item)
}

pub(super) fn read_plans(conn: &Connection, project_id: i64) -> Result<Vec<ItemPlanEntry>, DbError> {
    let mut statement = conn.prepare_cached(
        "SELECT item_id, state, text, plan_id, plan_name, plan_meta, agent, linked_at \
         FROM item_plans WHERE project_id = ?1 ORDER BY linked_at",
    )?;
    let rows = statement.query_map([project_id], |row| Ok(plan_from_row(row)))?;
    rows.map(|row| -> Result<ItemPlanEntry, DbError> { row? })
        .collect()
}

pub(super) fn plan_from_row(row: &Row<'_>) -> Result<ItemPlanEntry, DbError> {
    let item_id: String = row.get("item_id")?;
    let state: String = row.get("state")?;
    let agent: Option<String> = row.get::<_, Option<String>>("agent")?.map(|agent| canonical_agent_id(&agent));
    let plan_id: Option<String> = row.get("plan_id")?;
    let plan_name: Option<String> = row.get("plan_name")?;
    let plan_meta: Option<String> = row.get("plan_meta")?;
    if state != PROPOSED_PLAN && state != LINKED_PLAN {
        return Err(DbError::InvalidPlanState(state));
    }
    if let Some(agent) = agent.as_deref() {
        if Agent::from_stored(agent).is_none() {
            return Err(DbError::InvalidPlanAgent(agent.to_string()));
        }
    }
    let plan = match (plan_id, plan_name, plan_meta) {
        (Some(id), Some(name), Some(meta)) => Some(LinkedPlan { id, name, meta }),
        (None, None, None) => None,
        _ => {
            return Err(DbError::BacklogItemData {
                item_id,
                reason: LINKED_PLAN_INCOMPLETE.to_string(),
            })
        }
    };
    Ok(ItemPlanEntry {
        proposal: row.get("text")?,
        linked_at: row.get("linked_at")?,
        item_id,
        state,
        plan,
        agent,
    })
}
