use rusqlite::params;

use super::checks::{check_bounds, check_instructions, check_one_of};
use super::constants::{ENFORCEMENT_VALUES, FINAL_VALIDATION_VALUES, FLOW_END, FLOW_START, HUMAN_GATE_VALUES, MAX_PARALLEL, PAIR_TURN_LIMIT, STEP_MODE_VALUES, TASK_TURN_LIMIT, WORKTREE_POLICY_VALUES, is_orchestrator};
use super::drafts::OrchestrationSeed;
use super::model::{OrchestrationSettings, OrchestrationSnapshot};
use super::queries::{fetch_settings, read_snapshot};
use super::super::connection::Db;
use super::super::error::DbError;
use super::writes::{insert_layer, insert_team, upsert_placement, upsert_settings};

impl Db {
    pub fn orchestration(&self) -> Result<OrchestrationSnapshot, DbError> {
        let conn = self.conn()?;
        read_snapshot(&conn)
    }

    pub fn set_final_validation(&self, team_id: &str, mode: &str) -> Result<(), DbError> {
        check_one_of("final_validation", mode, FINAL_VALIDATION_VALUES)?;
        let conn = self.conn()?;
        let changed = conn.execute(
            "UPDATE orch_teams SET final_validation = ?2 WHERE id = ?1",
            params![team_id, mode],
        )?;
        if changed == 0 {
            return Err(DbError::TeamNotFound(team_id.to_string()));
        }
        Ok(())
    }

    pub fn save_settings(&self, settings: &OrchestrationSettings) -> Result<(), DbError> {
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
        upsert_settings(&conn, settings)
    }

    // Checagem da semente e inserções na mesma transação, com o lock da conexão do início ao fim.
    pub fn seed_orchestration(&self, seed: &OrchestrationSeed) -> Result<bool, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        if fetch_settings(&tx)?.is_some() {
            return Ok(false);
        }
        upsert_settings(&tx, &seed.settings)?;
        for layer in &seed.layers {
            insert_layer(&tx, layer)?;
        }
        check_instructions(seed.team.instructions.as_deref().unwrap_or_default())?;
        insert_team(&tx, &seed.team)?;
        for placement in &seed.placements {
            upsert_placement(&tx, placement)?;
        }
        tx.commit()?;
        Ok(true)
    }

    pub fn delete_placements_outside(&self, agent_ids: &[String]) -> Result<(), DbError> {
        let ids_json = serde_json::to_string(agent_ids)
            .expect("uma lista de textos sempre serializa para JSON");
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM orch_flow_edges \
             WHERE (from_node <> ?2 AND from_node NOT IN (SELECT value FROM json_each(?1))) \
                OR (to_node <> ?3 AND to_node NOT IN (SELECT value FROM json_each(?1)))",
            params![ids_json, FLOW_START, FLOW_END],
        )?;
        tx.execute(
            "DELETE FROM orch_placements WHERE agent_id NOT IN (SELECT value FROM json_each(?1))",
            params![ids_json],
        )?;
        tx.commit()?;
        Ok(())
    }
}
