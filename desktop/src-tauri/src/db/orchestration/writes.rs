use rusqlite::{params, Connection, OptionalExtension};

use super::checks::slug_of;
use super::constants::{
    FLOW_GRID_COLUMN_STEP, FLOW_GRID_MAX_X, FLOW_GRID_ORIGIN_X, FLOW_GRID_ORIGIN_Y,
    FLOW_GRID_ROW_STEP, VOCE_NODE,
};
use super::drafts::{LayerDraft, PlacementDraft, TeamDraft};
use super::model::OrchestrationSettings;
use super::queries::{fetch_settings, layer_exists, team_exists};
use super::rows::placement_from_row;
use super::sql::PLACEMENT_COLUMNS;
use super::super::error::DbError;
use super::team_flow::detach_agent_flow;

pub(super) fn grid_position(
    conn: &Connection,
    project_id: i64,
    draft: &PlacementDraft,
) -> Result<(f64, f64), DbError> {
    let layers_before: i64 = conn.query_row(
        "SELECT COUNT(*) FROM orch_layers own, orch_layers other \
         WHERE own.project_id = ?1 AND other.project_id = ?1 AND own.id = ?2 \
         AND (other.position < own.position OR (other.position = own.position AND other.id < own.id))",
        params![project_id, draft.layer_id],
        |row| row.get(0),
    )?;
    let last_peer_x: Option<f64> = conn.query_row(
        "SELECT MAX(pos_x) FROM orch_placements \
         WHERE project_id = ?1 AND team_id = ?2 AND layer_id = ?3 AND agent_id <> ?4",
        params![project_id, draft.team_id, draft.layer_id, draft.agent_id],
        |row| row.get(0),
    )?;
    Ok((
        last_peer_x.map_or(FLOW_GRID_ORIGIN_X, |x| {
            (x + FLOW_GRID_COLUMN_STEP).min(FLOW_GRID_MAX_X)
        }),
        FLOW_GRID_ORIGIN_Y + FLOW_GRID_ROW_STEP * layers_before as f64,
    ))
}

pub(in crate::db) fn ensure_settings(conn: &Connection, project_id: i64) -> Result<(), DbError> {
    if fetch_settings(conn, project_id)?.is_none() {
        upsert_settings(conn, project_id, &OrchestrationSettings::default())?;
    }
    Ok(())
}

pub(in crate::db) fn copy_missing_settings(conn: &Connection, source: i64, target: i64) -> Result<(), DbError> {
    if fetch_settings(conn, target)?.is_none() {
        upsert_settings(conn, target, &fetch_settings(conn, source)?.unwrap_or_default())?;
    }
    Ok(())
}

pub(super) fn upsert_settings(
    conn: &Connection,
    project_id: i64,
    settings: &OrchestrationSettings,
) -> Result<(), DbError> {
    conn.execute(
        "INSERT INTO orch_settings (project_id, enforcement, leader_agent, step_mode, human_gate, \
            max_parallel, pair_turn_limit, task_turn_limit, worktree_policy) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
         ON CONFLICT (project_id) DO UPDATE SET \
            enforcement = excluded.enforcement, leader_agent = excluded.leader_agent, \
            step_mode = excluded.step_mode, human_gate = excluded.human_gate, \
            max_parallel = excluded.max_parallel, pair_turn_limit = excluded.pair_turn_limit, \
            task_turn_limit = excluded.task_turn_limit, worktree_policy = excluded.worktree_policy",
        params![
            project_id,
            settings.enforcement,
            settings.leader_agent,
            settings.step_mode,
            settings.human_gate,
            settings.max_parallel,
            settings.pair_turn_limit,
            settings.task_turn_limit,
            settings.worktree_policy,
        ],
    )?;
    Ok(())
}

pub(super) fn insert_layer(
    conn: &Connection,
    project_id: i64,
    draft: &LayerDraft,
) -> Result<String, DbError> {
    let id = slug_of(&draft.name)?;
    if id == VOCE_NODE {
        return Err(DbError::ReservedLayerName(draft.name.clone()));
    }
    if layer_exists(conn, project_id, &id)? {
        return Err(DbError::LayerNameTaken(id));
    }
    conn.execute(
        "INSERT INTO orch_layers (project_id, id, name, description, position, kind, instructions) \
         VALUES (?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(position) + 1, 0) FROM orch_layers WHERE project_id = ?1), ?5, ?6)",
        params![
            project_id,
            id,
            draft.name,
            draft.description,
            draft.kind,
            draft.instructions
        ],
    )?;
    Ok(id)
}

pub(super) fn insert_team(
    conn: &Connection,
    project_id: i64,
    draft: &TeamDraft,
) -> Result<String, DbError> {
    let id = slug_of(&draft.name)?;
    if team_exists(conn, project_id, &id)? {
        return Err(DbError::TeamNameTaken(id));
    }
    conn.execute(
        "INSERT INTO orch_teams (project_id, id, name, position, instructions) \
         VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(position) + 1, 0) FROM orch_teams WHERE project_id = ?1), ?4)",
        params![
            project_id,
            id,
            draft.name,
            draft.instructions.as_deref().unwrap_or_default()
        ],
    )?;
    Ok(id)
}

pub(super) fn upsert_placement(
    conn: &Connection,
    project_id: i64,
    draft: &PlacementDraft,
) -> Result<(), DbError> {
    if !team_exists(conn, project_id, &draft.team_id)? {
        return Err(DbError::TeamNotFound(draft.team_id.clone()));
    }
    if !layer_exists(conn, project_id, &draft.layer_id)? {
        return Err(DbError::LayerNotFound(draft.layer_id.clone()));
    }
    let current = conn
        .query_row(
            &format!(
                "SELECT {PLACEMENT_COLUMNS} FROM orch_placements WHERE project_id = ?1 AND agent_id = ?2"
            ),
            params![project_id, draft.agent_id],
            placement_from_row,
        )
        .optional()?;
    if current
        .as_ref()
        .is_some_and(|placement| placement.team_id != draft.team_id)
    {
        detach_agent_flow(conn, project_id, &draft.agent_id)?;
    }
    let grid = grid_position(conn, project_id, draft)?;
    let pos_x = draft
        .pos_x
        .or(current.as_ref().map(|placement| placement.pos_x))
        .unwrap_or(grid.0);
    let pos_y = draft
        .pos_y
        .or(current.as_ref().map(|placement| placement.pos_y))
        .unwrap_or(grid.1);
    conn.execute(
        "INSERT INTO orch_placements (project_id, agent_id, team_id, layer_id, instructions, max_instances, \
            pos_x, pos_y, criteria, max_worktrees) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
         ON CONFLICT (project_id, agent_id) DO UPDATE SET \
            team_id = excluded.team_id, layer_id = excluded.layer_id, \
            instructions = excluded.instructions, max_instances = excluded.max_instances, \
            pos_x = excluded.pos_x, pos_y = excluded.pos_y, \
            criteria = excluded.criteria, max_worktrees = excluded.max_worktrees",
        params![
            project_id,
            draft.agent_id,
            draft.team_id,
            draft.layer_id,
            draft.instructions,
            draft.max_instances,
            pos_x,
            pos_y,
            draft.criteria,
            draft.max_worktrees
        ],
    )?;
    Ok(())
}
