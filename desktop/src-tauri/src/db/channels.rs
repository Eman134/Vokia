use rusqlite::{params, ErrorCode, Row};
use serde::Serialize;

use super::answered_history::clear_answered_history;
use super::connection::Db;
use super::error::DbError;
use super::free_id::FreeId;
use super::messages::ClearConversationScope;

pub(super) const CHANNEL_NAME_MAX_CHARS: usize = 32;
const CHANNEL_NAME: FreeId = FreeId::hyphenated(
    "SELECT EXISTS(SELECT 1 FROM channels WHERE project_id = ?1 AND name = ?2)",
)
.capped(CHANNEL_NAME_MAX_CHARS);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub id: i64,
    pub project_id: i64,
    pub name: String,
    pub members: Vec<String>,
    pub instructions: String,
    pub team_id: Option<String>,
    pub archived_at: Option<i64>,
    pub created_at: i64,
}

const CHANNEL_COLUMNS: &str =
    "id, project_id, name, members, instructions, team_id, archived_at, created_at";
const MEMBERS_COLUMN: usize = 3;

fn channel_from_row(row: &Row<'_>) -> rusqlite::Result<Channel> {
    let members: String = row.get(MEMBERS_COLUMN)?;
    let members = serde_json::from_str(&members).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            MEMBERS_COLUMN,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })?;
    Ok(Channel {
        id: row.get(0)?,
        project_id: row.get(1)?,
        name: row.get(2)?,
        members,
        instructions: row.get(4)?,
        team_id: row.get(5)?,
        archived_at: row.get(6)?,
        created_at: row.get(7)?,
    })
}

fn slugify_team_channel_name(raw: &str) -> String {
    let mut slug = String::new();
    let mut prev_hyphen = true;
    for ch in raw.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() {
            slug.push(lower);
            prev_hyphen = false;
        } else if !prev_hyphen {
            slug.push('-');
            prev_hyphen = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.chars().count() < 2 || slug == "geral" {
        if slug.is_empty() || slug == "geral" {
            return "flow".to_string();
        }
        slug.push_str("-flow");
    }
    if slug.chars().count() > CHANNEL_NAME_MAX_CHARS {
        slug = slug.chars().take(CHANNEL_NAME_MAX_CHARS).collect();
        while slug.ends_with('-') {
            slug.pop();
        }
    }
    if slug.chars().count() < 2 {
        "flow".to_string()
    } else {
        slug
    }
}

pub(super) fn unique_channel_name(
    conn: &rusqlite::Connection,
    project_id: i64,
    base: &str,
) -> Result<String, DbError> {
    CHANNEL_NAME.next(conn, project_id, base)
}

fn ensure_team_channels(conn: &rusqlite::Connection, project_id: i64) -> Result<(), DbError> {
    let project_exists: i64 = conn.query_row(
        "SELECT COUNT(1) FROM projects WHERE id = ?1",
        [project_id],
        |row| row.get(0),
    )?;
    if project_exists == 0 {
        return Ok(());
    }
    let mut team_stmt = conn.prepare_cached(
        "SELECT id, name, leader_agent, instructions FROM orch_teams \
         WHERE project_id = ?1 ORDER BY position, id",
    )?;
    let teams: Vec<(String, String, Option<String>, String)> = team_stmt
        .query_map([project_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<Result<_, _>>()?;
    for (team_id, team_name, leader_agent, instructions) in teams {
        let already_exists: i64 = conn.query_row(
            "SELECT COUNT(1) FROM channels WHERE project_id = ?1 AND team_id = ?2",
            params![project_id, team_id],
            |row| row.get(0),
        )?;
        if already_exists > 0 {
            continue;
        }
        let mut members_stmt = conn.prepare_cached(
            "SELECT agent_id FROM orch_placements WHERE project_id = ?1 AND team_id = ?2 ORDER BY agent_id",
        )?;
        let mut members: Vec<String> = members_stmt
            .query_map(params![project_id, &team_id], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        if let Some(leader) = leader_agent {
            if !leader.trim().is_empty() && !members.contains(&leader) {
                members.push(leader);
            }
        }
        let members_json =
            serde_json::to_string(&members).expect("uma lista de textos sempre serializa para JSON");
        let base_name = slugify_team_channel_name(&team_name);
        let channel_name = unique_channel_name(conn, project_id, &base_name)?;
        conn.execute(
            "INSERT INTO channels(project_id, name, members, instructions, team_id) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![project_id, channel_name, members_json, instructions.trim(), team_id],
        )?;
    }
    Ok(())
}

impl Db {
    pub fn list_channels(&self, project_id: i64) -> Result<Vec<Channel>, DbError> {
        let conn = self.conn()?;
        ensure_team_channels(&conn, project_id)?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT {CHANNEL_COLUMNS} FROM channels WHERE project_id = ?1 ORDER BY id"
        ))?;
        let rows = statement.query_map([project_id], channel_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn read_channel(&self, project_id: i64, id: i64) -> Result<Channel, DbError> {
        let conn = self.read_conn()?;
        conn.query_row(
            &format!("SELECT {CHANNEL_COLUMNS} FROM channels WHERE project_id = ?1 AND id = ?2"),
            params![project_id, id],
            channel_from_row,
        )
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => DbError::ChannelNotFound,
            other => DbError::Sqlite(other),
        })
    }

    pub fn set_channel_archived(
        &self,
        project_id: i64,
        id: i64,
        archived: bool,
    ) -> Result<Channel, DbError> {
        let conn = self.conn()?;
        let archived_at = if archived {
            let millis = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            Some(millis)
        } else {
            None
        };
        let updated = conn.execute(
            "UPDATE channels SET archived_at = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, id, archived_at],
        )?;
        if updated == 0 {
            return Err(DbError::ChannelNotFound);
        }
        Ok(conn.query_row(
            &format!("SELECT {CHANNEL_COLUMNS} FROM channels WHERE id = ?1"),
            [id],
            channel_from_row,
        )?)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn create_channel(
        &self,
        project_id: i64,
        name: &str,
        members: &[String],
    ) -> Result<Channel, DbError> {
        self.create_channel_with_instructions(project_id, name, members, "")
    }

    pub fn create_channel_with_instructions(
        &self,
        project_id: i64,
        name: &str,
        members: &[String],
        instructions: &str,
    ) -> Result<Channel, DbError> {
        let members_json =
            serde_json::to_string(members).expect("uma lista de textos sempre serializa para JSON");
        let conn = self.conn()?;
        let inserted = conn
            .execute(
                "INSERT INTO channels(project_id, name, members, instructions) \
                 SELECT id, ?2, ?3, ?4 FROM projects WHERE id = ?1",
                params![project_id, name, members_json, instructions.trim()],
            )
            .map_err(|error| match error.sqlite_error_code() {
                Some(ErrorCode::ConstraintViolation) => DbError::ChannelNameTaken(name.to_string()),
                _ => DbError::Sqlite(error),
            })?;
        if inserted == 0 {
            return Err(DbError::ProjectNotFound(project_id));
        }
        let channel = conn.query_row(
            &format!("SELECT {CHANNEL_COLUMNS} FROM channels WHERE id = last_insert_rowid()"),
            [],
            channel_from_row,
        )?;
        Ok(channel)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn update_channel(
        &self,
        project_id: i64,
        id: i64,
        name: &str,
        members: &[String],
    ) -> Result<Channel, DbError> {
        self.update_channel_with_instructions(project_id, id, name, members, "")
    }

    pub fn update_channel_with_instructions(
        &self,
        project_id: i64,
        id: i64,
        name: &str,
        members: &[String],
        instructions: &str,
    ) -> Result<Channel, DbError> {
        let members_json =
            serde_json::to_string(members).expect("uma lista de textos sempre serializa para JSON");
        let conn = self.conn()?;
        let updated = conn
            .execute(
                "UPDATE channels SET name = ?3, members = ?4, instructions = ?5 WHERE project_id = ?1 AND id = ?2",
                params![project_id, id, name, members_json, instructions.trim()],
            )
            .map_err(|error| match error.sqlite_error_code() {
                Some(ErrorCode::ConstraintViolation) => DbError::ChannelNameTaken(name.to_string()),
                _ => DbError::Sqlite(error),
            })?;
        if updated == 0 {
            return Err(DbError::ChannelNotFound);
        }
        Ok(conn.query_row(
            &format!("SELECT {CHANNEL_COLUMNS} FROM channels WHERE id = ?1"),
            [id],
            channel_from_row,
        )?)
    }

    pub fn delete_channel(&self, project_id: i64, id: i64) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let deleted = tx.execute(
            "DELETE FROM channels WHERE project_id = ?1 AND id = ?2",
            params![project_id, id],
        )?;
        if deleted == 0 {
            return Err(DbError::ChannelNotFound);
        }
        // Mensagem de card aberto pelo canal fica: ela pertence à thread do card.
        tx.execute(
            "DELETE FROM messages WHERE project_id = ?1 AND channel_id = ?2 AND NULLIF(item_id, '') IS NULL",
            params![project_id, id],
        )?;
        // Sem o canal, a Retomada de um pedido dele responde no #geral.
        tx.execute(
            "UPDATE orch_runs SET channel_id = NULL WHERE project_id = ?1 AND channel_id = ?2",
            params![project_id, id],
        )?;
        tx.execute(
            "UPDATE live_segments SET channel_id = NULL WHERE project_id = ?1 AND channel_id = ?2 AND NULLIF(item_id, '') IS NULL",
            params![project_id, id],
        )?;
        let scope = ClearConversationScope {
            kind: Some("channel".to_string()),
            channel_id: Some(id),
            item_id: None,
            item_ids: Vec::new(),
        };
        clear_answered_history(&tx, project_id, Some(&scope))?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/db_channels_tests.rs"]
mod tests;
