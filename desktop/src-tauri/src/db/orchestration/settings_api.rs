use rusqlite::params;

use super::checks::{check_bounds, check_instructions, check_one_of};
use super::constants::{
    is_orchestrator, ENFORCEMENT_VALUES, FINAL_VALIDATION_VALUES, FLOW_END, FLOW_START,
    HUMAN_GATE_VALUES, MAX_PARALLEL, PAIR_TURN_LIMIT, STEP_MODE_VALUES, TASK_TURN_LIMIT,
    WORKTREE_POLICY_VALUES,
};
use super::drafts::OrchestrationSeed;
use super::model::{OrchestrationSettings, OrchestrationSnapshot};
use super::queries::{active_project_id, fetch_settings, read_snapshot, read_snapshot_for_project};
use super::super::connection::Db;
use super::super::error::DbError;
use super::sql::INSERT_EDGE_SQL;
use super::writes::{insert_layer, insert_team, upsert_placement, upsert_settings};

impl Db {
    pub fn orchestration(&self) -> Result<OrchestrationSnapshot, DbError> {
        let conn = self.read_conn()?;
        read_snapshot(&conn)
    }

    pub fn orchestration_for_project(
        &self,
        project_id: i64,
    ) -> Result<OrchestrationSnapshot, DbError> {
        let conn = self.read_conn()?;
        read_snapshot_for_project(&conn, project_id)
    }

    pub fn set_final_validation(&self, team_id: &str, mode: &str) -> Result<(), DbError> {
        let conn = self.conn()?;
        let pid = active_project_id(&conn)?.ok_or(DbError::NoSelectedProject)?;
        drop(conn);
        self.set_final_validation_for_project(pid, team_id, mode)
    }

    pub fn set_final_validation_for_project(
        &self,
        project_id: i64,
        team_id: &str,
        mode: &str,
    ) -> Result<(), DbError> {
        check_one_of("final_validation", mode, FINAL_VALIDATION_VALUES)?;
        let conn = self.conn()?;
        let changed = conn.execute(
            "UPDATE orch_teams SET final_validation = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, team_id, mode],
        )?;
        if changed == 0 {
            return Err(DbError::TeamNotFound(team_id.to_string()));
        }
        Ok(())
    }

    pub fn save_settings(&self, settings: &OrchestrationSettings) -> Result<(), DbError> {
        let conn = self.conn()?;
        let pid = active_project_id(&conn)?.ok_or(DbError::NoSelectedProject)?;
        drop(conn);
        self.save_settings_for_project(pid, settings)
    }

    pub fn save_settings_for_project(
        &self,
        project_id: i64,
        settings: &OrchestrationSettings,
    ) -> Result<(), DbError> {
        check_one_of("enforcement", &settings.enforcement, ENFORCEMENT_VALUES)?;
        check_one_of("step_mode", &settings.step_mode, STEP_MODE_VALUES)?;
        check_one_of("human_gate", &settings.human_gate, HUMAN_GATE_VALUES)?;
        check_one_of(
            "worktree_policy",
            &settings.worktree_policy,
            WORKTREE_POLICY_VALUES,
        )?;
        check_bounds(&MAX_PARALLEL, settings.max_parallel)?;
        check_bounds(&PAIR_TURN_LIMIT, settings.pair_turn_limit)?;
        check_bounds(&TASK_TURN_LIMIT, settings.task_turn_limit)?;
        if is_orchestrator(&settings.leader_agent) {
            return Err(DbError::OrchestratorNotLeader);
        }
        let conn = self.conn()?;
        upsert_settings(&conn, project_id, settings)
    }

    pub fn seed_orchestration(&self, seed: &OrchestrationSeed) -> Result<bool, DbError> {
        let conn = self.conn()?;
        let Some(pid) = active_project_id(&conn)? else {
            return Ok(false);
        };
        drop(conn);
        self.seed_orchestration_for_project(pid, seed)
    }

    pub fn seed_orchestration_for_project(
        &self,
        project_id: i64,
        seed: &OrchestrationSeed,
    ) -> Result<bool, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        if fetch_settings(&tx, project_id)?.is_some() {
            return Ok(false);
        }
        upsert_settings(&tx, project_id, &seed.settings)?;
        for layer in &seed.layers {
            insert_layer(&tx, project_id, layer)?;
        }
        check_instructions(seed.team.instructions.as_deref().unwrap_or_default())?;
        let team_id = insert_team(&tx, project_id, &seed.team)?;
        for placement in &seed.placements {
            upsert_placement(&tx, project_id, placement)?;
        }
        tx.execute(
            "UPDATE orch_teams SET leader_agent = ?3, start_x = ?4, start_y = ?5, end_x = ?6, end_y = ?7 \
             WHERE project_id = ?1 AND id = ?2",
            params![
                project_id,
                team_id,
                seed.leader_agent,
                seed.start.as_ref().map(|p| p.x),
                seed.start.as_ref().map(|p| p.y),
                seed.end.as_ref().map(|p| p.x),
                seed.end.as_ref().map(|p| p.y),
            ],
        )?;
        for gateway in &seed.gateways {
            tx.execute(
                "INSERT INTO orch_flow_gateways (project_id, id, team_id, kind, pos_x, pos_y) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    project_id,
                    gateway.id,
                    team_id,
                    gateway.kind,
                    gateway.pos_x,
                    gateway.pos_y,
                ],
            )?;
        }
        for edge in &seed.edges {
            tx.execute(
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
                    edge.instructions,
                ],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }

    pub fn delete_placements_outside(&self, agent_ids: &[String]) -> Result<(), DbError> {
        let conn = self.conn()?;
        let Some(pid) = active_project_id(&conn)? else {
            return Ok(());
        };
        drop(conn);
        self.delete_placements_outside_for_project(pid, agent_ids)
    }

    pub fn delete_placements_outside_for_project(
        &self,
        project_id: i64,
        agent_ids: &[String],
    ) -> Result<(), DbError> {
        let ids_json = serde_json::to_string(agent_ids)
            .expect("uma lista de textos sempre serializa para JSON");
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        // Gateways também são nós das ligações, mas nunca estão no elenco.
        tx.execute(
            "WITH kept(id) AS (SELECT value FROM json_each(?2) \
                 UNION SELECT id FROM orch_flow_gateways WHERE project_id = ?1) \
             DELETE FROM orch_flow_edges \
             WHERE project_id = ?1 \
               AND ((from_node <> ?3 AND from_node NOT IN (SELECT id FROM kept)) \
                 OR (to_node <> ?4 AND to_node NOT IN (SELECT id FROM kept)))",
            params![project_id, ids_json, FLOW_START, FLOW_END],
        )?;
        tx.execute(
            "DELETE FROM orch_placements \
             WHERE project_id = ?1 AND agent_id NOT IN (SELECT value FROM json_each(?2))",
            params![project_id, ids_json],
        )?;
        tx.commit()?;
        Ok(())
    }
}
