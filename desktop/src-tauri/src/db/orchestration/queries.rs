use rusqlite::{params, Connection, OptionalExtension};

use super::model::{FlowEdge, FlowGateway, Layer, OrchestrationSettings, OrchestrationSnapshot, Placement, TaskStage, Team};
use super::rows::{edge_from_row, gateway_from_row, layer_from_row, placement_from_row, settings_from_row, stage_from_row, team_from_row};
use super::sql::{EDGE_COLUMNS, GATEWAY_COLUMNS, LAYER_COLUMNS, PLACEMENT_COLUMNS, SETTINGS_COLUMNS, STAGE_COLUMNS, TEAM_COLUMNS};
use super::super::error::DbError;

pub(super) fn row_exists(
    conn: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> Result<bool, DbError> {
    Ok(conn.query_row(&format!("SELECT EXISTS({sql})"), params, |row| row.get(0))?)
}

pub(super) fn ensure_project(conn: &Connection, project_id: i64) -> Result<(), DbError> {
    if row_exists(
        conn,
        "SELECT 1 FROM projects WHERE id = ?1",
        params![project_id],
    )? {
        Ok(())
    } else {
        Err(DbError::ProjectNotFound(project_id))
    }
}

pub(super) fn layer_exists(conn: &Connection, id: &str) -> Result<bool, DbError> {
    row_exists(conn, "SELECT 1 FROM orch_layers WHERE id = ?1", params![id])
}

pub(super) fn team_exists(conn: &Connection, id: &str) -> Result<bool, DbError> {
    row_exists(conn, "SELECT 1 FROM orch_teams WHERE id = ?1", params![id])
}

pub(super) fn fetch_settings(conn: &Connection) -> Result<Option<OrchestrationSettings>, DbError> {
    Ok(conn
        .query_row(
            &format!("SELECT {SETTINGS_COLUMNS} FROM orch_settings"),
            [],
            settings_from_row,
        )
        .optional()?)
}

pub(super) fn fetch_layer(conn: &Connection, id: &str) -> Result<Layer, DbError> {
    conn.query_row(
        &format!("SELECT {LAYER_COLUMNS} FROM orch_layers WHERE id = ?1"),
        params![id],
        layer_from_row,
    )
    .optional()?
    .ok_or_else(|| DbError::LayerNotFound(id.to_string()))
}

pub(super) fn fetch_team(conn: &Connection, id: &str) -> Result<Team, DbError> {
    conn.query_row(
        &format!("SELECT {TEAM_COLUMNS} FROM orch_teams WHERE id = ?1"),
        params![id],
        team_from_row,
    )
    .optional()?
    .ok_or_else(|| DbError::TeamNotFound(id.to_string()))
}

pub(super) fn fetch_placement(conn: &Connection, agent_id: &str) -> Result<Placement, DbError> {
    Ok(conn.query_row(
        &format!("SELECT {PLACEMENT_COLUMNS} FROM orch_placements WHERE agent_id = ?1"),
        params![agent_id],
        placement_from_row,
    )?)
}

pub(super) fn list_layers(conn: &Connection) -> Result<Vec<Layer>, DbError> {
    let mut statement = conn.prepare(&format!(
        "SELECT {LAYER_COLUMNS} FROM orch_layers ORDER BY position, id"
    ))?;
    let rows = statement.query_map([], layer_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn list_teams(conn: &Connection) -> Result<Vec<Team>, DbError> {
    let mut statement = conn.prepare(&format!(
        "SELECT {TEAM_COLUMNS} FROM orch_teams ORDER BY position, id"
    ))?;
    let rows = statement.query_map([], team_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn list_placements(conn: &Connection) -> Result<Vec<Placement>, DbError> {
    let mut statement = conn.prepare(&format!(
        "SELECT {PLACEMENT_COLUMNS} FROM orch_placements ORDER BY agent_id"
    ))?;
    let rows = statement.query_map([], placement_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn list_edges(conn: &Connection) -> Result<Vec<FlowEdge>, DbError> {
    let mut statement = conn.prepare(&format!(
        "SELECT {EDGE_COLUMNS} FROM orch_flow_edges ORDER BY team_id, position, id"
    ))?;
    let rows = statement.query_map([], edge_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn list_gateways(conn: &Connection) -> Result<Vec<FlowGateway>, DbError> {
    let mut statement = conn.prepare(&format!(
        "SELECT {GATEWAY_COLUMNS} FROM orch_flow_gateways ORDER BY team_id, id"
    ))?;
    let rows = statement.query_map([], gateway_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(in crate::db) fn read_snapshot(conn: &Connection) -> Result<OrchestrationSnapshot, DbError> {
    Ok(OrchestrationSnapshot {
        settings: fetch_settings(conn)?.unwrap_or_default(),
        layers: list_layers(conn)?,
        teams: list_teams(conn)?,
        placements: list_placements(conn)?,
        edges: list_edges(conn)?,
        gateways: list_gateways(conn)?,
        task_stages: list_task_stages(conn)?,
    })
}

pub(super) fn list_task_stages(conn: &Connection) -> Result<Vec<TaskStage>, DbError> {
    let mut statement = conn.prepare(&format!(
        "SELECT {STAGE_COLUMNS} FROM orch_task_stages ORDER BY project_id, item_id"
    ))?;
    let rows = statement.query_map([], stage_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn is_placed_in(conn: &Connection, team_id: &str, agent_id: &str) -> Result<bool, DbError> {
    row_exists(
        conn,
        "SELECT 1 FROM orch_placements WHERE team_id = ?1 AND agent_id = ?2",
        params![team_id, agent_id],
    )
}

pub(super) fn layer_ids(conn: &Connection) -> Result<Vec<String>, DbError> {
    let mut statement = conn.prepare("SELECT id FROM orch_layers")?;
    let rows = statement.query_map([], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}
