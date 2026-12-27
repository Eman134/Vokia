use std::collections::HashMap;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::super::connection::Db;
use super::super::error::DbError;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ContextUsage {
    pub sent_count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_sent_at: Option<i64>,
}

impl Db {
    // Um nó conta uma vez por envio, mesmo que apareça em mais de uma linha do contexto.
    pub fn record_context_usage(&self, project_id: i64, node_ids: &[String], now_ms: i64) -> Result<(), DbError> {
        if node_ids.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO context_usage (project_id, node_id, sent_count, first_sent_at, last_sent_at) \
                 SELECT id, ?2, 1, ?3, ?3 FROM projects WHERE id = ?1 \
                 ON CONFLICT(project_id, node_id) DO UPDATE SET \
                    sent_count = sent_count + 1, last_sent_at = excluded.last_sent_at",
            )?;
            for node_id in node_ids {
                stmt.execute(params![project_id, node_id, now_ms])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn context_usage(&self, project_id: i64) -> Result<HashMap<String, ContextUsage>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt =
            conn.prepare_cached("SELECT node_id, sent_count, last_sent_at FROM context_usage WHERE project_id = ?1")?;
        let rows = stmt.query_map([project_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                ContextUsage { sent_count: row.get(1)?, last_sent_at: row.get(2)? },
            ))
        })?;
        rows.collect::<rusqlite::Result<HashMap<_, _>>>().map_err(DbError::from)
    }
}

pub fn memory_node_id(memory_id: &str) -> String {
    format!("memory:{memory_id}")
}
