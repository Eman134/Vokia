use chrono::Local;
use rusqlite::{params, OptionalExtension};

use super::constants::IN_PROGRESS_COLUMN;
use super::model::BacklogItem;
use super::plan_cards::{parent_of, refresh_children, refresh_parent_of};
use super::rows::{ensure_item, ensure_project, read_item};
use super::sql::ITEM_COLUMNS;
use super::super::artifacts::delete_artifact;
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
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let mut statement = conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM backlog_items WHERE project_id = ?1 AND archived_at IS NOT NULL ORDER BY archived_at DESC, position ASC"
        ))?;
        let rows = statement.query_map([project_id], read_item)?;
        rows.collect::<rusqlite::Result<Vec<BacklogItem>>>()
            .map_err(Into::into)
    }

    pub fn delete_backlog_item(&self, project_id: i64, item_id: &str) -> Result<(), DbError> {
        self.delete_backlog_item_with_cascade(project_id, item_id, false)
    }

    pub fn delete_backlog_item_with_cascade(
        &self,
        project_id: i64,
        item_id: &str,
        cascade: bool,
    ) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let column: String = tx
            .query_row(
                "SELECT \"column\" FROM backlog_items WHERE project_id = ?1 AND id = ?2",
                params![project_id, item_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| DbError::BacklogItemNotFound(item_id.to_string()))?;
        if column == IN_PROGRESS_COLUMN {
            return Err(DbError::BacklogDeleteInProgress);
        }
        let plan_id: Option<String> = tx
            .query_row(
                "SELECT plan_id FROM item_plans WHERE project_id = ?1 AND item_id = ?2",
                params![project_id, item_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(plan_id) = plan_id {
            if !cascade {
                return Err(DbError::BacklogDeleteWithPlan);
            }
            if !plan_id.is_empty() {
                tx.execute(
                    "DELETE FROM backlog_items WHERE project_id = ?1 AND (parent = ?2 OR id LIKE ?3)",
                    params![project_id, item_id, format!("{plan_id}.%")],
                )?;
            } else {
                tx.execute(
                    "DELETE FROM backlog_items WHERE project_id = ?1 AND parent = ?2",
                    params![project_id, item_id],
                )?;
            }
            tx.execute(
                "DELETE FROM item_plans WHERE project_id = ?1 AND item_id = ?2",
                params![project_id, item_id],
            )?;
            delete_artifact(&tx, project_id, item_id)?;
        }
        let parent = parent_of(&tx, project_id, item_id)?;
        tx.execute(
            "DELETE FROM backlog_items WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id],
        )?;
        if let Some(parent) = parent {
            refresh_children(&tx, project_id, &parent)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_plan_cascade(&self, project_id: i64, plan_id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let item_id: String = tx
            .query_row(
                "SELECT item_id FROM artifacts WHERE project_id = ?1 AND id = ?2",
                params![project_id, plan_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| DbError::ArtifactNotFound(plan_id.to_string()))?;
        tx.execute(
            "DELETE FROM backlog_items WHERE project_id = ?1 AND id LIKE ?2",
            params![project_id, format!("{plan_id}.%")],
        )?;
        tx.execute(
            "DELETE FROM item_plans WHERE project_id = ?1 AND (plan_id = ?2 OR item_id = ?3)",
            params![project_id, plan_id, item_id],
        )?;
        delete_artifact(&tx, project_id, &item_id)?;
        tx.execute(
            "UPDATE backlog_items SET plan = NULL, plan_note = NULL WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id],
        )?;
        refresh_children(&tx, project_id, &item_id)?;
        tx.commit()?;
        Ok(())
    }
}
