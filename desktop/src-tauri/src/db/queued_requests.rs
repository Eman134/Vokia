use rusqlite::{OptionalExtension, params, Row};
use serde::{Deserialize, Serialize};

use crate::events::Agent;
use crate::state::RequestContext;

use super::connection::Db;
use super::error::DbError;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QueuedRequestRecord {
    pub id: i64,
    pub project_id: i64,
    pub to: Agent,
    pub text: String,
    pub channel_id: Option<i64>,
    pub item_id: Option<String>,
    pub attachments: Vec<String>,
    pub position: i64,
    pub user_authored: bool,
    pub worktree_path: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum QueueScope {
    #[default]
    Project,
    Conversation,
}

#[derive(Clone, Debug)]
pub struct PersistedFlowJob {
    pub id: i64,
    pub project_id: i64,
    pub agent: Agent,
    pub text: String,
    pub context: RequestContext,
}

fn parse_stored_agent(value: &str, col: usize) -> rusqlite::Result<Agent> {
    Agent::from_stored(value).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            col,
            rusqlite::types::Type::Text,
            format!("agente inválido: {value}").into(),
        )
    })
}

fn attachments_to_json(attachments: &[String]) -> String {
    serde_json::to_string(attachments).unwrap_or_else(|_| "[]".into())
}

fn queued_request_from_row(row: &Row<'_>) -> rusqlite::Result<QueuedRequestRecord> {
    let attachments_json: String = row.get(6)?;
    let attachments: Vec<String> = serde_json::from_str(&attachments_json).unwrap_or_default();
    let raw_agent: String = row.get(2)?;
    Ok(QueuedRequestRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        to: parse_stored_agent(&raw_agent, 2)?,
        text: row.get(3)?,
        channel_id: row.get(4)?,
        item_id: row.get(5)?,
        attachments,
        position: row.get(7)?,
        user_authored: row.get(8)?,
        worktree_path: row.get(9)?,
    })
}

fn flow_job_from_row(row: &Row<'_>) -> rusqlite::Result<PersistedFlowJob> {
    let context_json: String = row.get(4)?;
    let context: RequestContext = serde_json::from_str(&context_json).unwrap_or_default();
    let raw_agent: String = row.get(2)?;
    Ok(PersistedFlowJob {
        id: row.get(0)?,
        project_id: row.get(1)?,
        agent: parse_stored_agent(&raw_agent, 2)?,
        text: row.get(3)?,
        context,
    })
}

impl Db {
    pub fn list_queued_requests(&self) -> Result<Vec<QueuedRequestRecord>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(
            "SELECT id, project_id, to_agent, text, channel_id, item_id, attachments, position, user_authored, worktree_path
             FROM queued_requests
             ORDER BY position ASC, id ASC",
        )?;
        let rows = statement.query_map([], queued_request_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn enqueue_queued_request(
        &self,
        project_id: i64,
        to: &Agent,
        text: &str,
        channel_id: Option<i64>,
        item_id: Option<&str>,
        attachments: &[String],
        user_authored: bool,
        worktree_path: Option<&str>,
    ) -> Result<QueuedRequestRecord, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let position: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM queued_requests",
            [],
            |row| row.get(0),
        )?;
        let attachments_json = attachments_to_json(attachments);
        tx.execute(
            "INSERT INTO queued_requests (project_id, to_agent, text, channel_id, item_id, attachments, position, user_authored, worktree_path)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                project_id,
                to.as_str(),
                text,
                channel_id,
                item_id,
                attachments_json,
                position,
                user_authored,
                worktree_path
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(QueuedRequestRecord {
            id,
            project_id,
            to: to.clone(),
            text: text.to_string(),
            channel_id,
            item_id: item_id.map(str::to_string),
            attachments: attachments.to_vec(),
            position,
            user_authored,
            worktree_path: worktree_path.map(str::to_string),
        })
    }

    pub fn queued_request_project(&self, id: i64) -> Result<Option<i64>, DbError> {
        Ok(self
            .conn()?
            .query_row("SELECT project_id FROM queued_requests WHERE id = ?1", [id], |row| row.get(0))
            .optional()?)
    }

    pub fn update_queued_request(
        &self,
        id: i64,
        text: &str,
        attachments: Option<&[String]>,
    ) -> Result<bool, DbError> {
        let conn = self.conn()?;
        let updated = conn.execute(
            "UPDATE queued_requests SET text = ?2, attachments = COALESCE(?3, attachments) WHERE id = ?1",
            params![id, text, attachments.map(attachments_to_json)],
        )?;
        Ok(updated > 0)
    }

    pub fn move_queued_request(
        &self,
        id: i64,
        direction: &str,
        scope: QueueScope,
    ) -> Result<bool, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let entries: Vec<(i64, i64)> = {
            let mut statement = tx.prepare_cached(
                "SELECT other.id, other.position
                 FROM queued_requests AS other
                 JOIN queued_requests AS target ON target.id = ?1 AND target.project_id = other.project_id
                 WHERE ?2 = 0 OR (
                     other.item_id IS target.item_id
                     AND (target.item_id IS NOT NULL OR COALESCE(other.channel_id, 0) = COALESCE(target.channel_id, 0))
                 )
                 ORDER BY other.position ASC, other.id ASC",
            )?;
            let by_conversation = scope == QueueScope::Conversation;
            let rows = statement
                .query_map(params![id, by_conversation], |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        let Some(index) = entries.iter().position(|(row_id, _)| *row_id == id) else {
            return Ok(false);
        };
        let neighbor = match direction {
            "up" if index > 0 => index - 1,
            "down" if index + 1 < entries.len() => index + 1,
            _ => return Ok(false),
        };
        let (id_a, pos_a) = entries[index];
        let (id_b, pos_b) = entries[neighbor];
        tx.execute(
            "UPDATE queued_requests SET position = ?2 WHERE id = ?1",
            params![id_a, pos_b],
        )?;
        tx.execute(
            "UPDATE queued_requests SET position = ?2 WHERE id = ?1",
            params![id_b, pos_a],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn remove_queued_request(&self, id: i64) -> Result<bool, DbError> {
        let conn = self.conn()?;
        let deleted = conn.execute("DELETE FROM queued_requests WHERE id = ?1", [id])?;
        Ok(deleted > 0)
    }

    pub fn enqueue_flow_job(
        &self,
        project_id: i64,
        agent: &Agent,
        text: &str,
        context: &RequestContext,
    ) -> Result<i64, DbError> {
        let conn = self.conn()?;
        let context_json = serde_json::to_string(context).unwrap_or_else(|_| "{}".into());
        conn.execute(
            "INSERT INTO flow_queue (project_id, agent, text, context_json) VALUES (?1, ?2, ?3, ?4)",
            params![project_id, agent.as_str(), text, context_json],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn remove_flow_job(&self, id: i64) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute("DELETE FROM flow_queue WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn clear_flow_queue_for_session(
        &self,
        project_id: i64,
        agent: &Agent,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "DELETE FROM flow_queue WHERE project_id = ?1 AND agent = ?2",
            params![project_id, agent.as_str()],
        )?;
        Ok(())
    }

    pub fn list_flow_queue(&self) -> Result<Vec<PersistedFlowJob>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(
            "SELECT id, project_id, agent, text, context_json
             FROM flow_queue
             ORDER BY id ASC",
        )?;
        let rows = statement.query_map([], flow_job_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
#[path = "../../tests/db_queued_requests_tests.rs"]
mod tests;
