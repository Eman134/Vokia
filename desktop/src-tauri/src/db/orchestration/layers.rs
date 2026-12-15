use rusqlite::params;

use super::checks::{check_instructions, check_name, check_one_of};
use super::constants::LAYER_KIND_VALUES;
use super::drafts::LayerDraft;
use super::model::Layer;
use super::queries::{fetch_layer, layer_exists, layer_ids, row_exists};
use super::super::connection::Db;
use super::super::error::DbError;
use super::writes::insert_layer;

impl Db {

    pub fn save_layer(&self, draft: &LayerDraft) -> Result<Layer, DbError> {
        check_name(&draft.name)?;
        check_one_of("kind", &draft.kind, LAYER_KIND_VALUES)?;
        check_instructions(&draft.instructions)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let id = match &draft.id {
            Some(id) => {
                let changed = tx.execute(
                    "UPDATE orch_layers SET name = ?2, description = ?3, kind = ?4, instructions = ?5 \
                     WHERE id = ?1",
                    params![id, draft.name, draft.description, draft.kind, draft.instructions],
                )?;
                if changed == 0 {
                    return Err(DbError::LayerNotFound(id.clone()));
                }
                id.clone()
            }
            None => insert_layer(&tx, draft)?,
        };
        let layer = fetch_layer(&tx, &id)?;
        tx.commit()?;
        Ok(layer)
    }

    pub fn delete_layer(&self, id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        if !layer_exists(&tx, id)? {
            return Err(DbError::LayerNotFound(id.to_string()));
        }
        if row_exists(
            &tx,
            "SELECT 1 FROM orch_placements WHERE layer_id = ?1",
            params![id],
        )? {
            return Err(DbError::LayerHasAgents(id.to_string()));
        }
        tx.execute("DELETE FROM orch_layers WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn reorder_layers(&self, ids: &[String]) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let mut current = layer_ids(&tx)?;
        let mut requested = ids.to_vec();
        current.sort();
        requested.sort();
        if current != requested {
            return Err(DbError::LayerOrderInvalid);
        }
        for (position, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE orch_layers SET position = ?2 WHERE id = ?1",
                params![id, position as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
