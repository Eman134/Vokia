use std::collections::HashSet;

use rusqlite::{params, OptionalExtension};

use super::connection::Db;
use super::error::DbError;

impl Db {
    // Cards ativos com PR vinculado, em todos os projetos: o observador roda a cada minuto e não precisa do quadro inteiro.
    pub fn cards_with_linked_pr(&self) -> Result<Vec<(i64, String)>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(
            "SELECT DISTINCT b.project_id, b.id FROM backlog_items b, \
                 json_each(CASE WHEN json_valid(b.links) THEN b.links ELSE '[]' END) link \
             WHERE b.archived_at IS NULL AND b.\"column\" <> 'Done' \
               AND LOWER(json_extract(link.value, '$.kind')) = 'pr' \
             ORDER BY b.project_id, b.id",
        )?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn open_card_ids(&self, project_id: i64) -> Result<HashSet<String>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(
            "SELECT id FROM backlog_items WHERE project_id = ?1 AND archived_at IS NULL AND \"column\" <> 'Done'",
        )?;
        let rows = statement.query_map([project_id], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<HashSet<_>>>()?)
    }

    pub fn pr_reaction(&self, project_id: i64, item_id: &str) -> Result<Option<String>, DbError> {
        let conn = self.read_conn()?;
        Ok(conn
            .query_row(
                "SELECT signature FROM pr_watch_state WHERE project_id = ?1 AND item_id = ?2",
                params![project_id, item_id],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn save_pr_reaction(&self, project_id: i64, item_id: &str, signature: &str, now_ms: i64) -> Result<(), DbError> {
        self.conn()?.execute(
            "INSERT INTO pr_watch_state (project_id, item_id, signature, updated_at) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(project_id, item_id) DO UPDATE SET signature = excluded.signature, updated_at = excluded.updated_at",
            params![project_id, item_id, signature, now_ms],
        )?;
        Ok(())
    }

    pub fn forget_pr_reaction(&self, project_id: i64, item_id: &str) -> Result<(), DbError> {
        self.conn()?.execute(
            "DELETE FROM pr_watch_state WHERE project_id = ?1 AND item_id = ?2",
            params![project_id, item_id],
        )?;
        Ok(())
    }
}
