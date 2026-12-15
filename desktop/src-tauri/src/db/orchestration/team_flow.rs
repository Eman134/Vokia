use rusqlite::{params, Connection, OptionalExtension};

use crate::orchestration::flow_validation::validate_flow;

use super::checks::{check_flow_shape, flow_field_error};
use super::constants::{ACTION_DELEGATE, FLOW_START, START_EDGE_EVENT, START_EDGE_KIND};
use super::drafts::{PlacementDraft, TeamFlowDraft};
use super::model::OrchestrationSnapshot;
use super::queries::{is_placed_in, read_snapshot, row_exists, team_exists};
use super::rows::placement_from_row;
use super::sql::{INSERT_EDGE_SQL, PLACEMENT_COLUMNS};
use super::super::connection::Db;
use super::super::error::DbError;
use super::writes::upsert_placement;

// Líder e início andam juntos: o líder do time é o destino da única seta de início, e só um agente do time pode ser.
pub(super) fn set_start_edge(conn: &Connection, team_id: &str, leader: &str) -> Result<(), DbError> {
    if !is_placed_in(conn, team_id, leader)? {
        return Err(DbError::FlowNodeOutsideTeam(leader.to_string()));
    }
    clear_start_edge(conn, team_id)?;
    conn.execute(
        "INSERT INTO orch_flow_edges (team_id, from_node, to_node, when_event, action, kind, position) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, \
            (SELECT COALESCE(MAX(position) + 1, 0) FROM orch_flow_edges WHERE team_id = ?1))",
        params![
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

pub(super) fn clear_start_edge(conn: &Connection, team_id: &str) -> Result<(), DbError> {
    conn.execute(
        "DELETE FROM orch_flow_edges WHERE team_id = ?1 AND from_node = ?2",
        params![team_id, FLOW_START],
    )?;
    Ok(())
}

// Saiu do time (ou da orquestração): as setas dele somem e, se era o líder do time, o time fica sem líder.
pub(super) fn detach_agent_flow(conn: &Connection, agent_id: &str) -> Result<(), DbError> {
    conn.execute(
        "UPDATE orch_teams SET leader_agent = NULL WHERE leader_agent = ?1 \
         AND id IN (SELECT team_id FROM orch_placements WHERE agent_id = ?1)",
        params![agent_id],
    )?;
    conn.execute(
        "DELETE FROM orch_flow_edges WHERE from_node = ?1 OR to_node = ?1",
        params![agent_id],
    )?;
    Ok(())
}
fn check_gateway_ids_free(conn: &Connection, team_id: &str, draft: &TeamFlowDraft) -> Result<(), DbError> {
    for gateway in &draft.gateways {
        let taken = row_exists(
            conn,
            "SELECT 1 FROM orch_flow_gateways WHERE id = ?1 AND team_id <> ?2",
            params![gateway.id, team_id],
        )?;
        if taken {
            return Err(flow_field_error("gateways", &gateway.id));
        }
    }
    Ok(())
}

fn remove_agents_outside(conn: &Connection, team_id: &str, draft: &TeamFlowDraft) -> Result<(), DbError> {
    let placed: Vec<String> = {
        let mut statement = conn.prepare("SELECT agent_id FROM orch_placements WHERE team_id = ?1")?;
        let rows = statement.query_map(params![team_id], |row| row.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for agent in placed.iter().filter(|agent| !draft.has_node(agent)) {
        detach_agent_flow(conn, agent)?;
        conn.execute("DELETE FROM orch_placements WHERE agent_id = ?1", params![agent])?;
    }
    Ok(())
}

fn place_flow_nodes(conn: &Connection, team_id: &str, draft: &TeamFlowDraft) -> Result<(), DbError> {
    for node in &draft.nodes {
        let kept = conn
            .query_row(
                &format!("SELECT {PLACEMENT_COLUMNS} FROM orch_placements WHERE agent_id = ?1"),
                params![node.agent_id],
                placement_from_row,
            )
            .optional()?;
        upsert_placement(conn, &PlacementDraft::for_flow_node(node, team_id, kept))?;
    }
    Ok(())
}

fn replace_edges_and_gateways(conn: &Connection, team_id: &str, draft: &TeamFlowDraft) -> Result<(), DbError> {
    conn.execute("DELETE FROM orch_flow_edges WHERE team_id = ?1", params![team_id])?;
    conn.execute("DELETE FROM orch_flow_gateways WHERE team_id = ?1", params![team_id])?;
    for gateway in &draft.gateways {
        conn.execute(
            "INSERT INTO orch_flow_gateways (id, team_id, kind, pos_x, pos_y) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![gateway.id, team_id, gateway.kind, gateway.pos_x, gateway.pos_y],
        )?;
    }
    for edge in &draft.edges {
        conn.execute(
            INSERT_EDGE_SQL,
            params![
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

fn update_team_ends(conn: &Connection, team_id: &str, draft: &TeamFlowDraft) -> Result<(), DbError> {
    conn.execute(
        "UPDATE orch_teams SET leader_agent = ?2, start_x = ?3, start_y = ?4, end_x = ?5, end_y = ?6 \
         WHERE id = ?1",
        params![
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
    // A estrutura do fluxo só muda aqui, de uma vez: fluxo inválido não grava nada. Os agentes do time que não vêm
    // no rascunho saem do time; os que vêm mantêm as instruções, os critérios, as instâncias e o máximo de worktrees.
    pub fn save_team_flow(
        &self,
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
        if !team_exists(&tx, team_id)? {
            return Err(DbError::TeamNotFound(team_id.to_string()));
        }
        check_gateway_ids_free(&tx, team_id, draft)?;
        remove_agents_outside(&tx, team_id, draft)?;
        place_flow_nodes(&tx, team_id, draft)?;
        replace_edges_and_gateways(&tx, team_id, draft)?;
        update_team_ends(&tx, team_id, draft)?;
        let snapshot = read_snapshot(&tx)?;
        tx.commit()?;
        Ok(snapshot)
    }
}
