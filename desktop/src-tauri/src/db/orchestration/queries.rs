use rusqlite::{params, Connection, OptionalExtension};

use super::model::{
    FlowEdge, FlowGateway, Layer, OrchestrationSettings, OrchestrationSnapshot, Placement,
    TaskStage, Team,
};
use super::rows::{
    edge_from_row, gateway_from_row, layer_from_row, placement_from_row, settings_from_row,
    stage_from_row, team_from_row,
};
use super::sql::{
    EDGE_COLUMNS, GATEWAY_COLUMNS, LAYER_COLUMNS, PLACEMENT_COLUMNS, SETTINGS_COLUMNS,
    STAGE_COLUMNS, TEAM_COLUMNS,
};
use super::super::error::DbError;

pub(super) fn row_exists(
    conn: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> Result<bool, DbError> {
    Ok(conn.query_row(&format!("SELECT EXISTS({sql})"), params, |row| row.get(0))?)
}

pub(in crate::db) fn ensure_project(conn: &Connection, project_id: i64) -> Result<(), DbError> {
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

pub(in crate::db) fn active_project_id(conn: &Connection) -> Result<Option<i64>, DbError> {
    Ok(conn
        .query_row(
            "SELECT id FROM projects ORDER BY selected DESC, pinned DESC, id LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?)
}

pub(super) fn layer_exists(
    conn: &Connection,
    project_id: i64,
    id: &str,
) -> Result<bool, DbError> {
    row_exists(
        conn,
        "SELECT 1 FROM orch_layers WHERE project_id = ?1 AND id = ?2",
        params![project_id, id],
    )
}

pub(super) fn team_exists(
    conn: &Connection,
    project_id: i64,
    id: &str,
) -> Result<bool, DbError> {
    row_exists(
        conn,
        "SELECT 1 FROM orch_teams WHERE project_id = ?1 AND id = ?2",
        params![project_id, id],
    )
}

pub(super) fn fetch_settings(
    conn: &Connection,
    project_id: i64,
) -> Result<Option<OrchestrationSettings>, DbError> {
    Ok(conn
        .query_row(
            &format!("SELECT {SETTINGS_COLUMNS} FROM orch_settings WHERE project_id = ?1"),
            params![project_id],
            settings_from_row,
        )
        .optional()?)
}

pub(super) fn fetch_layer(
    conn: &Connection,
    project_id: i64,
    id: &str,
) -> Result<Layer, DbError> {
    conn.query_row(
        &format!("SELECT {LAYER_COLUMNS} FROM orch_layers WHERE project_id = ?1 AND id = ?2"),
        params![project_id, id],
        layer_from_row,
    )
    .optional()?
    .ok_or_else(|| DbError::LayerNotFound(id.to_string()))
}

pub(super) fn fetch_team(
    conn: &Connection,
    project_id: i64,
    id: &str,
) -> Result<Team, DbError> {
    conn.query_row(
        &format!("SELECT {TEAM_COLUMNS} FROM orch_teams WHERE project_id = ?1 AND id = ?2"),
        params![project_id, id],
        team_from_row,
    )
    .optional()?
    .ok_or_else(|| DbError::TeamNotFound(id.to_string()))
}

pub(super) fn fetch_placement(
    conn: &Connection,
    project_id: i64,
    agent_id: &str,
) -> Result<Placement, DbError> {
    Ok(conn.query_row(
        &format!(
            "SELECT {PLACEMENT_COLUMNS} FROM orch_placements WHERE project_id = ?1 AND agent_id = ?2"
        ),
        params![project_id, agent_id],
        placement_from_row,
    )?)
}

pub(super) fn list_layers(conn: &Connection, project_id: i64) -> Result<Vec<Layer>, DbError> {
    let mut statement = conn.prepare_cached(&format!(
        "SELECT {LAYER_COLUMNS} FROM orch_layers WHERE project_id = ?1 ORDER BY position, id"
    ))?;
    let rows = statement.query_map(params![project_id], layer_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn list_teams(conn: &Connection, project_id: i64) -> Result<Vec<Team>, DbError> {
    let mut statement = conn.prepare_cached(&format!(
        "SELECT {TEAM_COLUMNS} FROM orch_teams WHERE project_id = ?1 ORDER BY position, id"
    ))?;
    let rows = statement.query_map(params![project_id], team_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn list_placements(
    conn: &Connection,
    project_id: i64,
) -> Result<Vec<Placement>, DbError> {
    let mut statement = conn.prepare_cached(&format!(
        "SELECT {PLACEMENT_COLUMNS} FROM orch_placements WHERE project_id = ?1 ORDER BY agent_id"
    ))?;
    let rows = statement.query_map(params![project_id], placement_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn list_edges(conn: &Connection, project_id: i64) -> Result<Vec<FlowEdge>, DbError> {
    let mut statement = conn.prepare_cached(&format!(
        "SELECT {EDGE_COLUMNS} FROM orch_flow_edges WHERE project_id = ?1 ORDER BY team_id, position, id"
    ))?;
    let rows = statement.query_map(params![project_id], edge_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn list_gateways(
    conn: &Connection,
    project_id: i64,
) -> Result<Vec<FlowGateway>, DbError> {
    let mut statement = conn.prepare_cached(&format!(
        "SELECT {GATEWAY_COLUMNS} FROM orch_flow_gateways WHERE project_id = ?1 ORDER BY team_id, id"
    ))?;
    let rows = statement.query_map(params![project_id], gateway_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(in crate::db) fn read_snapshot_for_project(
    conn: &Connection,
    project_id: i64,
) -> Result<OrchestrationSnapshot, DbError> {
    Ok(OrchestrationSnapshot {
        settings: fetch_settings(conn, project_id)?.unwrap_or_default(),
        layers: list_layers(conn, project_id)?,
        teams: list_teams(conn, project_id)?,
        placements: list_placements(conn, project_id)?,
        edges: list_edges(conn, project_id)?,
        gateways: list_gateways(conn, project_id)?,
        task_stages: list_task_stages(conn, project_id)?,
    })
}

pub(in crate::db) fn read_snapshot(conn: &Connection) -> Result<OrchestrationSnapshot, DbError> {
    let Some(project_id) = active_project_id(conn)? else {
        return Ok(OrchestrationSnapshot {
            settings: OrchestrationSettings::default(),
            layers: Vec::new(),
            teams: Vec::new(),
            placements: Vec::new(),
            edges: Vec::new(),
            gateways: Vec::new(),
            task_stages: Vec::new(),
        });
    };
    read_snapshot_for_project(conn, project_id)
}

pub(super) fn list_task_stages(
    conn: &Connection,
    project_id: i64,
) -> Result<Vec<TaskStage>, DbError> {
    let mut statement = conn.prepare_cached(&format!(
        "SELECT {STAGE_COLUMNS} FROM orch_task_stages WHERE project_id = ?1 ORDER BY project_id, item_id"
    ))?;
    let rows = statement.query_map(params![project_id], stage_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn is_placed_in(
    conn: &Connection,
    project_id: i64,
    team_id: &str,
    agent_id: &str,
) -> Result<bool, DbError> {
    row_exists(
        conn,
        "SELECT 1 FROM orch_placements WHERE project_id = ?1 AND team_id = ?2 AND agent_id = ?3",
        params![project_id, team_id, agent_id],
    )
}

pub(super) fn layer_ids(conn: &Connection, project_id: i64) -> Result<Vec<String>, DbError> {
    let mut statement =
        conn.prepare_cached("SELECT id FROM orch_layers WHERE project_id = ?1")?;
    let rows = statement.query_map(params![project_id], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}
