use rusqlite::params;

use super::checks::{check_bounds, check_canvas, check_instructions};
use super::constants::{MAX_INSTANCES, MAX_WORKTREES, is_orchestrator};
use super::drafts::PlacementDraft;
use super::model::Placement;
use super::queries::fetch_placement;
use super::super::connection::Db;
use super::super::error::DbError;
use super::team_flow::detach_agent_flow;
use super::writes::upsert_placement;

impl Db {

    // Uma posição por agente: posicionar de novo move o agente em vez de criar outra.
    pub fn place_agent(&self, draft: &PlacementDraft) -> Result<Placement, DbError> {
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
        upsert_placement(&tx, draft)?;
        let placement = fetch_placement(&tx, &draft.agent_id)?;
        tx.commit()?;
        Ok(placement)
    }

    // O agente continua no elenco e volta para "Sem posição"; posição inexistente já é o resultado pedido.
    pub fn unplace_agent(&self, agent_id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        detach_agent_flow(&tx, agent_id)?;
        tx.execute(
            "DELETE FROM orch_placements WHERE agent_id = ?1",
            params![agent_id],
        )?;
        tx.commit()?;
        Ok(())
    }
}
