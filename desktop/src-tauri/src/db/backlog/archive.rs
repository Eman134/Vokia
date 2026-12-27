use chrono::Local;
use rusqlite::params;

use super::model::BacklogItem;
use super::plan_cards::refresh_parent_of;
use super::rows::{ensure_item, ensure_project, read_item};
use super::sql::ITEM_COLUMNS;
use super::super::connection::Db;
use super::super::error::DbError;

impl Db {

    pub fn archive_backlog_item(&self, project_id: i64, item_id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let changed = tx.execute(
            "UPDATE backlog_items SET archived_at = ?3 WHERE project_id = ?1 AND id = ?2 AND archived_at IS NULL",
            params![project_id, item_id, Local::now().to_rfc3339()],
        )?;
        if changed == 1 {
            refresh_parent_of(&tx, project_id, item_id)?;
            tx.commit()?;
            return Ok(());
        }
        ensure_item(&tx, project_id, item_id)?;
        Err(DbError::BacklogItemArchived)
    }

    pub fn restore_backlog_item(&self, project_id: i64, item_id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let changed = tx.execute(
            "UPDATE backlog_items SET archived_at = NULL WHERE project_id = ?1 AND id = ?2 AND archived_at IS NOT NULL",
            params![project_id, item_id],
        )?;
        if changed == 1 {
            refresh_parent_of(&tx, project_id, item_id)?;
            tx.commit()?;
            return Ok(());
        }
        ensure_item(&tx, project_id, item_id)?;
        Err(DbError::BacklogItemNotArchived)
    }

    pub fn list_archived_items(&self, project_id: i64) -> Result<Vec<BacklogItem>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT {ITEM_COLUMNS} FROM backlog_items WHERE project_id = ?1 AND archived_at IS NOT NULL ORDER BY archived_at DESC, position ASC"
        ))?;
        let rows = statement.query_map([project_id], read_item)?;
        rows.collect::<rusqlite::Result<Vec<BacklogItem>>>()
            .map_err(Into::into)
    }
}
