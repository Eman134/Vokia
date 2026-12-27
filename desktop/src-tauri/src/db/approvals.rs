use rusqlite::params;
use serde::Serialize;

use super::connection::Db;
use super::error::DbError;

#[derive(Default)]
pub struct ApprovalHistory {
    pub approved: u32,
    pub last_denied_at: Option<u64>,
}

// Mesmo formato do resultado de permissão que a conversa desenha (sem o `type`, que o frontend acrescenta).
#[derive(Clone, Debug, Serialize)]
pub struct PermissionResult {
    pub agent: String,
    pub detail: String,
    pub outcome: String,
    pub time: i64,
    #[serde(rename = "channelId", skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<i64>,
    #[serde(rename = "itemId", skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
}

impl Db {
    pub fn record_permission_result(&self, project_id: i64, result: &PermissionResult) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO permission_results(project_id, agent, detail, outcome, created_at, channel_id, item_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![project_id, result.agent, result.detail, result.outcome, result.time, result.channel_id, result.item_id],
        )?;
        Ok(())
    }

    pub fn permission_results(&self, project_id: i64, limit: i64) -> Result<Vec<PermissionResult>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(
            "SELECT agent, detail, outcome, created_at, channel_id, item_id FROM ( \
                 SELECT id, agent, detail, outcome, created_at, channel_id, item_id FROM permission_results \
                 WHERE project_id = ?1 ORDER BY id DESC LIMIT ?2 \
             ) ORDER BY id",
        )?;
        let rows = statement.query_map(params![project_id, limit], |row| {
            Ok(PermissionResult {
                agent: row.get(0)?,
                detail: row.get(1)?,
                outcome: row.get(2)?,
                time: row.get(3)?,
                channel_id: row.get(4)?,
                item_id: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn approval_history(
        &self,
        project_id: i64,
        tool: &str,
        command: &str,
        root: Option<&str>,
    ) -> Result<ApprovalHistory, DbError> {
        let conn = self.read_conn()?;
        let approval_key = root.unwrap_or(command);
        let (approved, last_denied_at) = conn.query_row(
            "SELECT \
               COALESCE((SELECT approved_count FROM permission_approvals \
                         WHERE project_id = ?1 AND tool = ?2 AND command = ?3), 0), \
               (SELECT last_denied_at FROM permission_denials \
                WHERE project_id = ?1 AND tool = ?2 AND command = ?4)",
            params![project_id, tool, approval_key, command],
            |row| Ok((row.get::<_, u32>(0)?, row.get::<_, Option<i64>>(1)?)),
        )?;
        Ok(ApprovalHistory {
            approved,
            last_denied_at: last_denied_at.map(|time| time as u64),
        })
    }

    pub fn record_approval(
        &self,
        project_id: i64,
        tool: &str,
        command: &str,
        root: Option<&str>,
        time: u64,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        let approval_key = root.unwrap_or(command);
        conn.execute(
            "INSERT INTO permission_approvals(project_id, tool, command, approved_count, last_approved_at) \
             VALUES (?1, ?2, ?3, 1, ?4) \
             ON CONFLICT(project_id, tool, command) \
             DO UPDATE SET approved_count = approved_count + 1, last_approved_at = ?4",
            params![project_id, tool, approval_key, time as i64],
        )?;
        Ok(())
    }

    pub fn record_denial(
        &self,
        project_id: i64,
        tool: &str,
        command: &str,
        time: u64,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO permission_denials(project_id, tool, command, denied_count, last_denied_at) \
             VALUES (?1, ?2, ?3, 1, ?4) \
             ON CONFLICT(project_id, tool, command) \
             DO UPDATE SET denied_count = denied_count + 1, last_denied_at = ?4",
            params![project_id, tool, command, time as i64],
        )?;
        Ok(())
    }
}
