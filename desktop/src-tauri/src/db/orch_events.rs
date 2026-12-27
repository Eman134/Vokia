use rusqlite::params;
use serde::Serialize;
use serde_json::Value;

use super::connection::Db;
use super::error::DbError;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchEventRecord {
    pub id: i64,
    pub project_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub kind: String,
    pub payload: Value,
    pub created_at: i64,
}

impl Db {
    pub fn append_orch_event(
        &self,
        project_id: i64,
        item_id: Option<&str>,
        agent: Option<&str>,
        kind: &str,
        payload: &Value,
        created_at: i64,
    ) -> Result<i64, DbError> {
        let conn = self.conn()?;
        let serialized = serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_string());
        conn.execute(
            "INSERT INTO orch_events (project_id, item_id, agent, kind, payload, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![project_id, item_id, agent, kind, serialized, created_at],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_orch_events(
        &self,
        project_id: i64,
        item_id: Option<&str>,
        before_id: Option<i64>,
        limit: usize,
    ) -> Result<Vec<OrchEventRecord>, DbError> {
        let conn = self.read_conn()?;
        let effective_limit = limit.clamp(1, 200) as i64;
        let mut stmt = conn.prepare_cached(
            "SELECT id, project_id, item_id, agent, kind, payload, created_at \
             FROM orch_events \
             WHERE project_id = ?1 \
               AND (?2 IS NULL OR item_id = ?2) \
               AND (?3 IS NULL OR id < ?3) \
             ORDER BY id DESC LIMIT ?4",
        )?;
        let rows = stmt.query_map(
            params![project_id, item_id, before_id, effective_limit],
            |row| {
                let raw_payload: String = row.get(5)?;
                let payload = serde_json::from_str::<Value>(&raw_payload)
                    .unwrap_or_else(|_| Value::Object(Default::default()));
                Ok(OrchEventRecord {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    item_id: row.get(2)?,
                    agent: row.get(3)?,
                    kind: row.get(4)?,
                    payload,
                    created_at: row.get(6)?,
                })
            },
        )?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}
