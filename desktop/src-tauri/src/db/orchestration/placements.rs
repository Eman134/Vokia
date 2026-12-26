use rusqlite::params;

use super::checks::{check_bounds, check_canvas, check_instructions};
use super::constants::{is_orchestrator, MAX_INSTANCES, MAX_WORKTREES};
use super::drafts::PlacementDraft;
use super::model::Placement;
use super::queries::{active_project_id, fetch_placement};
use super::super::connection::Db;
use super::super::error::DbError;
use super::team_flow::detach_agent_flow;
use super::writes::upsert_placement;

impl Db {
    pub fn place_agent(&self, draft: &PlacementDraft) -> Result<Placement, DbError> {
        let conn = self.conn()?;
        let pid = active_project_id(&conn)?.ok_or(DbError::NoSelectedProject)?;
        drop(conn);
        self.place_agent_for_project(pid, draft)
    }

    pub fn place_agent_for_project(
        &self,
        project_id: i64,
        draft: &PlacementDraft,
    ) -> Result<Placement, DbError> {
        if is_orchestrator(&draft.agent_id) {
            return Err(DbError::OrchestratorNotPlaceable);
        }
        check_bounds(&MAX_INSTANCES, draft.max_instances)?;
        check_instructions(&draft.instructions)?;
        check_instructions(&draft.criteria)?;
        if let Some(max_worktrees) = draft.max_worktrees {
            check_bounds(&MAX_WORKTREES, max_worktrees)?;
        }
        if let Some(pos_x) = draft.pos_x {
            check_canvas("pos_x", pos_x)?;
        }
        if let Some(pos_y) = draft.pos_y {
            check_canvas("pos_y", pos_y)?;
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        upsert_placement(&tx, project_id, draft)?;
        let placement = fetch_placement(&tx, project_id, &draft.agent_id)?;
        tx.commit()?;
        Ok(placement)
    }

    pub fn unplace_agent(&self, agent_id: &str) -> Result<(), DbError> {
        let conn = self.conn()?;
        let pid = active_project_id(&conn)?.ok_or(DbError::NoSelectedProject)?;
        drop(conn);
        self.unplace_agent_for_project(pid, agent_id)
    }

    pub fn unplace_agent_for_project(
        &self,
        project_id: i64,
        agent_id: &str,
    ) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        detach_agent_flow(&tx, project_id, agent_id)?;
        tx.execute(
            "DELETE FROM orch_placements WHERE project_id = ?1 AND agent_id = ?2",
            params![project_id, agent_id],
        )?;
        tx.commit()?;
        Ok(())
    }
}
