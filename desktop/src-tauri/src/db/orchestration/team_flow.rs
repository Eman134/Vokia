use rusqlite::{params, Connection, OptionalExtension};

use crate::orchestration::flow_validation::validate_flow;

use super::checks::{check_flow_shape, flow_field_error};
use super::constants::{ACTION_DELEGATE, FLOW_START, START_EDGE_EVENT, START_EDGE_KIND};
use super::drafts::{PlacementDraft, TeamFlowDraft};
use super::model::OrchestrationSnapshot;
use super::queries::{active_project_id, is_placed_in, read_snapshot_for_project, row_exists, team_exists};
use super::rows::placement_from_row;
use super::sql::{INSERT_EDGE_SQL, PLACEMENT_COLUMNS};
use super::super::connection::Db;
use super::super::error::DbError;
use super::writes::upsert_placement;

pub(super) fn set_start_edge(
    conn: &Connection,
    project_id: i64,
    team_id: &str,
    leader: &str,
) -> Result<(), DbError> {
    if !is_placed_in(conn, project_id, team_id, leader)? {
        return Err(DbError::FlowNodeOutsideTeam(leader.to_string()));
    }
    // Com o mesmo líder a ligação fica como está: recriá-la perderia curva, instruções e saída padrão.
    conn.execute(
        "DELETE FROM orch_flow_edges \
         WHERE project_id = ?1 AND team_id = ?2 AND from_node = ?3 AND to_node <> ?4",
        params![project_id, team_id, FLOW_START, leader],
    )?;
    conn.execute(
        "INSERT INTO orch_flow_edges (project_id, team_id, from_node, to_node, when_event, action, kind, position) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, \
            (SELECT COALESCE(MAX(position) + 1, 0) FROM orch_flow_edges WHERE project_id = ?1 AND team_id = ?2)) \
         ON CONFLICT (project_id, team_id, from_node, to_node) DO NOTHING",
        params![
            project_id,
            team_id,
            FLOW_START,
            leader,
            START_EDGE_EVENT,
            ACTION_DELEGATE,
            START_EDGE_KIND
        ],
    )?;
    Ok(())
}

pub(super) fn clear_start_edge(
    conn: &Connection,
    project_id: i64,
    team_id: &str,
) -> Result<(), DbError> {
    conn.execute(
        "DELETE FROM orch_flow_edges WHERE project_id = ?1 AND team_id = ?2 AND from_node = ?3",
        params![project_id, team_id, FLOW_START],
    )?;
    Ok(())
}

pub(super) fn detach_agent_flow(
    conn: &Connection,
    project_id: i64,
    agent_id: &str,
) -> Result<(), DbError> {
    conn.execute(
        "UPDATE orch_teams SET leader_agent = NULL \
         WHERE project_id = ?1 AND leader_agent = ?2 \
         AND id IN (SELECT team_id FROM orch_placements WHERE project_id = ?1 AND agent_id = ?2)",
        params![project_id, agent_id],
    )?;
    conn.execute(
        "DELETE FROM orch_flow_edges WHERE project_id = ?1 AND (from_node = ?2 OR to_node = ?2)",
        params![project_id, agent_id],
    )?;
    Ok(())
}

fn check_gateway_ids_free(
    conn: &Connection,
    project_id: i64,
    team_id: &str,
    draft: &TeamFlowDraft,
) -> Result<(), DbError> {
    for gateway in &draft.gateways {
        let taken = row_exists(
            conn,
            "SELECT 1 FROM orch_flow_gateways WHERE project_id = ?1 AND id = ?2 AND team_id <> ?3",
            params![project_id, gateway.id, team_id],
        )?;
        if taken {
            return Err(flow_field_error("gateways", &gateway.id));
        }
    }
    Ok(())
}

fn remove_agents_outside(
    conn: &Connection,
    project_id: i64,
    team_id: &str,
    draft: &TeamFlowDraft,
) -> Result<(), DbError> {
    let placed: Vec<String> = {
        let mut statement = conn.prepare_cached(
            "SELECT agent_id FROM orch_placements WHERE project_id = ?1 AND team_id = ?2",
        )?;
        let rows = statement.query_map(params![project_id, team_id], |row| row.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for agent in placed.iter().filter(|agent| !draft.has_node(agent)) {
        detach_agent_flow(conn, project_id, agent)?;
        conn.execute(
            "DELETE FROM orch_placements WHERE project_id = ?1 AND agent_id = ?2",
            params![project_id, agent],
        )?;
    }
    Ok(())
}

fn place_flow_nodes(
    conn: &Connection,
    project_id: i64,
    team_id: &str,
    draft: &TeamFlowDraft,
) -> Result<(), DbError> {
    for node in &draft.nodes {
        let kept = conn
            .query_row(
                &format!(
                    "SELECT {PLACEMENT_COLUMNS} FROM orch_placements WHERE project_id = ?1 AND agent_id = ?2"
                ),
                params![project_id, node.agent_id],
                placement_from_row,
            )
            .optional()?;
        upsert_placement(
            conn,
            project_id,
            &PlacementDraft::for_flow_node(node, team_id, kept),
        )?;
    }
    Ok(())
}

fn replace_edges_and_gateways(
    conn: &Connection,
    project_id: i64,
    team_id: &str,
    draft: &TeamFlowDraft,
) -> Result<(), DbError> {
    conn.execute(
        "DELETE FROM orch_flow_edges WHERE project_id = ?1 AND team_id = ?2",
        params![project_id, team_id],
    )?;
    conn.execute(
        "DELETE FROM orch_flow_gateways WHERE project_id = ?1 AND team_id = ?2",
        params![project_id, team_id],
    )?;
    for gateway in &draft.gateways {
        conn.execute(
            "INSERT INTO orch_flow_gateways (project_id, id, team_id, kind, pos_x, pos_y) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                project_id,
                gateway.id,
                team_id,
                gateway.kind,
                gateway.pos_x,
                gateway.pos_y
            ],
        )?;
    }
    for edge in &draft.edges {
        conn.execute(
            INSERT_EDGE_SQL,
            params![
                project_id,
                team_id,
                edge.from_node,
                edge.to_node,
                edge.link,
                edge.sync_mode,
                edge.when_event,
                edge.is_default,
                edge.action,
                edge.kind,
                edge.turn_limit,
                edge.curve,
                edge.instructions
            ],
        )?;
    }
    Ok(())
}

fn update_team_ends(
    conn: &Connection,
    project_id: i64,
    team_id: &str,
    draft: &TeamFlowDraft,
) -> Result<(), DbError> {
    conn.execute(
        "UPDATE orch_teams SET leader_agent = ?3, start_x = ?4, start_y = ?5, end_x = ?6, end_y = ?7 \
         WHERE project_id = ?1 AND id = ?2",
        params![
            project_id,
            team_id,
            draft.leader(),
            draft.start.as_ref().map(|point| point.x),
            draft.start.as_ref().map(|point| point.y),
            draft.end.as_ref().map(|point| point.x),
            draft.end.as_ref().map(|point| point.y)
        ],
    )?;
    Ok(())
}

impl Db {
    pub fn save_team_flow(
        &self,
        team_id: &str,
        draft: &TeamFlowDraft,
        name_of: &dyn Fn(&str) -> String,
    ) -> Result<OrchestrationSnapshot, DbError> {
        let conn = self.conn()?;
        let pid = active_project_id(&conn)?.ok_or(DbError::NoSelectedProject)?;
        drop(conn);
        self.save_team_flow_for_project(pid, team_id, draft, name_of)
    }

    pub fn save_team_flow_for_project(
        &self,
        project_id: i64,
        team_id: &str,
        draft: &TeamFlowDraft,
        name_of: &dyn Fn(&str) -> String,
    ) -> Result<OrchestrationSnapshot, DbError> {
        check_flow_shape(draft)?;
        let problems = validate_flow(draft, name_of);
        if !problems.is_empty() {
            return Err(DbError::FlowInvalid(problems));
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        if !team_exists(&tx, project_id, team_id)? {
            return Err(DbError::TeamNotFound(team_id.to_string()));
        }
        check_gateway_ids_free(&tx, project_id, team_id, draft)?;
        remove_agents_outside(&tx, project_id, team_id, draft)?;
        place_flow_nodes(&tx, project_id, team_id, draft)?;
        replace_edges_and_gateways(&tx, project_id, team_id, draft)?;
        update_team_ends(&tx, project_id, team_id, draft)?;
        let snapshot = read_snapshot_for_project(&tx, project_id)?;
        tx.commit()?;
        Ok(snapshot)
    }
}
