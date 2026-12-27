use std::sync::atomic::{AtomicU64, Ordering};

use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Serialize};

use super::backlog::next_card_id;
use super::connection::Db;
use super::channels::{unique_channel_name, CHANNEL_NAME_MAX_CHARS};
use super::error::DbError;
use super::orchestration::ensure_project;

static EPH_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_ephemeral_id() -> String {
    let now = chrono::Utc::now().timestamp_millis();
    let seq = EPH_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("eph-{now:x}-{seq}")
}

const ROOM_COLUMNS: &str = "id, kind, title, project_id, members, instructions, \
    auto_cleanup_hours, created_at, last_activity_at, is_temporary, provider_id, model, reasoning_effort, \
    EXISTS(SELECT 1 FROM settings WHERE key = 'concluded_room:' || ephemeral_rooms.id)";

// Marca na tabela de ajustes: uma coluna nova mudaria a versão do esquema e obrigaria a recriar o banco.
fn concluded_key(room_id: &str) -> String {
    format!("concluded_room:{room_id}")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralMember {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<i64>,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralRoom {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub project_id: Option<i64>,
    pub members: Vec<EphemeralMember>,
    pub instructions: String,
    pub auto_cleanup_hours: Option<i64>,
    pub created_at: i64,
    pub last_activity_at: i64,
    pub is_temporary: bool,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    pub is_concluded: bool,
}

impl EphemeralRoom {
    pub fn is_direct_provider(&self) -> bool {
        self.members.is_empty()
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralMessage {
    pub id: i64,
    pub room_id: String,
    pub from_agent: String,
    pub to_agent: String,
    pub text: String,
    pub activity: Option<String>,
    pub usage: Option<String>,
    pub created_at: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewEphemeralRoom {
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub project_id: Option<i64>,
    #[serde(default)]
    pub members: Vec<EphemeralMember>,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub auto_cleanup_hours: Option<i64>,
    #[serde(default = "default_true")]
    pub is_temporary: bool,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromoteEphemeralResult {
    pub project_id: i64,
    pub mode: String,
    pub channel_id: Option<i64>,
    pub item_id: Option<String>,
}

fn room_from_row(row: &Row<'_>) -> rusqlite::Result<EphemeralRoom> {
    let members_raw: String = row.get(4)?;
    let members: Vec<EphemeralMember> = serde_json::from_str(&members_raw).unwrap_or_default();
    let is_temp_int: i64 = row.get(9)?;
    Ok(EphemeralRoom {
        id: row.get(0)?,
        kind: row.get(1)?,
        title: row.get(2)?,
        project_id: row.get(3)?,
        members,
        instructions: row.get(5)?,
        auto_cleanup_hours: row.get(6)?,
        created_at: row.get(7)?,
        last_activity_at: row.get(8)?,
        is_temporary: is_temp_int != 0,
        provider_id: row.get(10)?,
        model: row.get(11)?,
        reasoning_effort: row.get(12)?,
        is_concluded: row.get(13)?,
    })
}

fn select_room(conn: &Connection, room_id: &str) -> Result<Option<EphemeralRoom>, DbError> {
    Ok(conn
        .query_row(
            &format!("SELECT {ROOM_COLUMNS} FROM ephemeral_rooms WHERE id = ?1"),
            [room_id],
            room_from_row,
        )
        .optional()?)
}

fn require_room(conn: &Connection, room_id: &str) -> Result<EphemeralRoom, DbError> {
    select_room(conn, room_id)?
        .ok_or_else(|| DbError::Unavailable(format!("Sala {room_id} não encontrada.")))
}

fn message_from_row(row: &Row<'_>) -> rusqlite::Result<EphemeralMessage> {
    Ok(EphemeralMessage {
        id: row.get(0)?,
        room_id: row.get(1)?,
        from_agent: row.get(2)?,
        to_agent: row.get(3)?,
        text: row.get(4)?,
        activity: row.get(5)?,
        usage: row.get(6)?,
        created_at: row.get(7)?,
    })
}

pub(super) fn insert_message(
    tx: &Transaction<'_>,
    room_id: &str,
    from_agent: &str,
    to_agent: &str,
    text: &str,
    activity: Option<&str>,
    usage: Option<&str>,
) -> Result<EphemeralMessage, DbError> {
    tx.execute(
        "INSERT INTO ephemeral_messages (room_id, from_agent, to_agent, text, activity, usage) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![room_id, from_agent, to_agent, text, activity, usage],
    )?;
    let msg_id = tx.last_insert_rowid();
    tx.execute(
        "UPDATE ephemeral_rooms SET last_activity_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) \
         WHERE id = ?1",
        [room_id],
    )?;
    let message = tx.query_row(
        "SELECT id, room_id, from_agent, to_agent, text, activity, usage, created_at \
         FROM ephemeral_messages WHERE id = ?1",
        [msg_id],
        message_from_row,
    )?;
    // Anexo citado numa mensagem gravada deixa de ser rascunho; sem isto a próxima abertura do app o apagaria.
    tx.execute(
        "UPDATE attachments SET sent_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) \
         WHERE sent_at IS NULL AND instr(?1, replace(path, '\\', '/')) > 0",
        [text],
    )?;
    Ok(message)
}

impl Db {
    pub fn list_ephemeral_rooms(&self) -> Result<Vec<EphemeralRoom>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(&format!(
            "SELECT {ROOM_COLUMNS} FROM ephemeral_rooms ORDER BY last_activity_at DESC, created_at DESC"
        ))?;
        let rows = stmt.query_map([], room_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn read_ephemeral_room(&self, room_id: &str) -> Result<Option<EphemeralRoom>, DbError> {
        let conn = self.read_conn()?;
        select_room(&conn, room_id)
    }

    pub fn create_ephemeral_room(&self, draft: &NewEphemeralRoom) -> Result<EphemeralRoom, DbError> {
        let kind = match draft.kind.as_str() {
            "channel" => "channel",
            _ => "chat",
        };
        let title = draft.title.trim();
        let final_title = if title.is_empty() {
            if !draft.is_temporary {
                "Nova thread"
            } else if kind == "channel" {
                "Temp channel"
            } else {
                "Temp chat"
            }
        } else {
            title
        };
        let conn = self.conn()?;
        if let Some(pid) = draft.project_id {
            ensure_project(&conn, pid)?;
        }
        let id = next_ephemeral_id();
        let members_json = serde_json::to_string(&draft.members).unwrap_or_else(|_| "[]".into());
        let cleanup = if draft.is_temporary {
            draft.auto_cleanup_hours
        } else {
            None
        };
        conn.execute(
            "INSERT INTO ephemeral_rooms \
             (id, kind, title, project_id, members, instructions, auto_cleanup_hours, is_temporary, provider_id, model, reasoning_effort) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                id,
                kind,
                final_title,
                draft.project_id,
                members_json,
                draft.instructions.trim(),
                cleanup,
                i64::from(draft.is_temporary),
                draft.provider_id.as_deref().filter(|s| !s.trim().is_empty()),
                draft.model.as_deref().filter(|s| !s.trim().is_empty()),
                draft.reasoning_effort.as_deref().filter(|s| !s.trim().is_empty()),
            ],
        )?;
        require_room(&conn, &id)
    }

    pub fn save_ephemeral_room(&self, room_id: &str) -> Result<EphemeralRoom, DbError> {
        self.set_ephemeral_room_temporary(room_id, false, None)
    }

    pub fn set_ephemeral_room_temporary(
        &self,
        room_id: &str,
        is_temporary: bool,
        auto_cleanup_hours: Option<i64>,
    ) -> Result<EphemeralRoom, DbError> {
        let conn = self.conn()?;
        let cleanup = if is_temporary {
            Some(auto_cleanup_hours.unwrap_or(24).max(1))
        } else {
            None
        };
        let changed = conn.execute(
            "UPDATE ephemeral_rooms SET is_temporary = ?2, auto_cleanup_hours = ?3, \
             last_activity_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) WHERE id = ?1",
            params![room_id, i64::from(is_temporary), cleanup],
        )?;
        if changed == 0 {
            return Err(DbError::Unavailable(format!("Sala {room_id} não encontrada.")));
        }
        require_room(&conn, room_id)
    }

    pub fn update_ephemeral_room_model(
        &self,
        room_id: &str,
        provider_id: Option<&str>,
        model: Option<&str>,
        reasoning_effort: Option<&str>,
    ) -> Result<EphemeralRoom, DbError> {
        let conn = self.conn()?;
        let changed = conn.execute(
            "UPDATE ephemeral_rooms SET provider_id = ?2, model = ?3, reasoning_effort = ?4, \
             last_activity_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) WHERE id = ?1",
            params![
                room_id,
                provider_id.filter(|s| !s.trim().is_empty()),
                model.filter(|s| !s.trim().is_empty()),
                reasoning_effort.filter(|s| !s.trim().is_empty()),
            ],
        )?;
        if changed == 0 {
            return Err(DbError::Unavailable(format!("Sala {room_id} não encontrada.")));
        }
        require_room(&conn, room_id)
    }

    pub fn update_ephemeral_room_members(
        &self,
        room_id: &str,
        kind: &str,
        members: &[EphemeralMember],
        provider_id: Option<&str>,
        model: Option<&str>,
        reasoning_effort: Option<&str>,
    ) -> Result<EphemeralRoom, DbError> {
        let safe_kind = if kind == "channel" { "channel" } else { "chat" };
        let members_json = serde_json::to_string(members).unwrap_or_else(|_| "[]".into());
        let conn = self.conn()?;
        let changed = conn.execute(
            "UPDATE ephemeral_rooms SET kind = ?2, members = ?3, provider_id = ?4, model = ?5, reasoning_effort = ?6, \
             last_activity_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) WHERE id = ?1",
            params![
                room_id,
                safe_kind,
                members_json,
                provider_id.filter(|s| !s.trim().is_empty()),
                model.filter(|s| !s.trim().is_empty()),
                reasoning_effort.filter(|s| !s.trim().is_empty()),
            ],
        )?;
        if changed == 0 {
            return Err(DbError::Unavailable(format!("Sala {room_id} não encontrada.")));
        }
        require_room(&conn, room_id)
    }

    pub fn update_ephemeral_room_project(
        &self,
        room_id: &str,
        project_id: Option<i64>,
    ) -> Result<EphemeralRoom, DbError> {
        let conn = self.conn()?;
        if let Some(pid) = project_id {
            ensure_project(&conn, pid)?;
        }
        let changed = conn.execute(
            "UPDATE ephemeral_rooms SET project_id = ?2, \
             last_activity_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) WHERE id = ?1",
            params![room_id, project_id],
        )?;
        if changed == 0 {
            return Err(DbError::Unavailable(format!("Sala temporária {room_id} não encontrada.")));
        }
        require_room(&conn, room_id)
    }

    pub fn rename_ephemeral_room(
        &self,
        room_id: &str,
        title: &str,
    ) -> Result<EphemeralRoom, DbError> {
        let clean: String = title.trim().chars().take(80).collect();
        if clean.is_empty() {
            return Err(DbError::Unavailable("Título inválido.".into()));
        }
        let conn = self.conn()?;
        let changed = conn.execute(
            "UPDATE ephemeral_rooms SET title = ?2 WHERE id = ?1",
            params![room_id, clean],
        )?;
        if changed == 0 {
            return Err(DbError::Unavailable(format!("Sala temporária {room_id} não encontrada.")));
        }
        require_room(&conn, room_id)
    }

    pub fn append_ephemeral_message(
        &self,
        room_id: &str,
        from_agent: &str,
        to_agent: &str,
        text: &str,
        activity: Option<&str>,
        usage: Option<&str>,
    ) -> Result<EphemeralMessage, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let message = insert_message(&tx, room_id, from_agent, to_agent, text, activity, usage)?;
        tx.commit()?;
        Ok(message)
    }

    pub fn list_ephemeral_messages(
        &self,
        room_id: &str,
        limit: i64,
    ) -> Result<Vec<EphemeralMessage>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT id, room_id, from_agent, to_agent, text, activity, usage, created_at \
             FROM (SELECT * FROM ephemeral_messages WHERE room_id = ?1 ORDER BY id DESC LIMIT ?2) \
             ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![room_id, limit.max(1).min(500)], message_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // Conversa concluída deixa de ser temporária: a limpeza automática a apagaria da lista de concluídas.
    pub fn set_ephemeral_room_concluded(&self, room_id: &str, concluded: bool) -> Result<EphemeralRoom, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        require_room(&tx, room_id)?;
        if concluded {
            tx.execute("INSERT OR IGNORE INTO settings (key, value) VALUES (?1, '1')", [concluded_key(room_id)])?;
            tx.execute("UPDATE ephemeral_rooms SET is_temporary = 0, auto_cleanup_hours = NULL WHERE id = ?1", [room_id])?;
        } else {
            tx.execute("DELETE FROM settings WHERE key = ?1", [concluded_key(room_id)])?;
        }
        let room = require_room(&tx, room_id)?;
        tx.commit()?;
        Ok(room)
    }

    pub fn discard_ephemeral_room(&self, room_id: &str) -> Result<bool, DbError> {
        let conn = self.conn()?;
        let deleted = conn.execute("DELETE FROM ephemeral_rooms WHERE id = ?1", [room_id])?;
        conn.execute("DELETE FROM settings WHERE key = ?1", [concluded_key(room_id)])?;
        Ok(deleted > 0)
    }

    pub fn clear_ephemeral_messages(&self, room_id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM ephemeral_messages WHERE room_id = ?1", [room_id])?;
        tx.execute("DELETE FROM ephemeral_sessions WHERE room_id = ?1", [room_id])?;
        tx.execute(
            "UPDATE ephemeral_rooms SET last_activity_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) WHERE id = ?1",
            [room_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn cleanup_expired_ephemeral_rooms(&self, now_ms: i64) -> Result<Vec<String>, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let expired: Vec<String> = tx
            .prepare(
                "SELECT id FROM ephemeral_rooms \
                 WHERE is_temporary = 1 \
                   AND auto_cleanup_hours IS NOT NULL \
                   AND (?1 - last_activity_at) >= (auto_cleanup_hours * 3600000)",
            )?
            .query_map([now_ms], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        for id in &expired {
            tx.execute("DELETE FROM ephemeral_rooms WHERE id = ?1", [id])?;
        }
        tx.commit()?;
        Ok(expired)
    }

    pub fn promote_ephemeral_room(
        &self,
        room_id: &str,
        target_project_id: i64,
        mode: &str,
        name: &str,
    ) -> Result<PromoteEphemeralResult, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, target_project_id)?;
        let room = require_room(&tx, room_id)?;

        let messages: Vec<EphemeralMessage> = tx
            .prepare(
                "SELECT id, room_id, from_agent, to_agent, text, activity, usage, created_at \
                 FROM ephemeral_messages WHERE room_id = ?1 ORDER BY id ASC",
            )?
            .query_map([room_id], message_from_row)?
            .collect::<Result<_, _>>()?;

        let clean_name = name.trim();
        let effective_name = if clean_name.is_empty() {
            room.title.as_str()
        } else {
            clean_name
        };

        let result = if mode == "task" || mode == "task_thread" {
            let (item_id, position) = next_card_id(&tx, target_project_id, effective_name)?;
            let who = room
                .members
                .first()
                .map(|m| m.agent_id.as_str())
                .unwrap_or("argo");
            let description = messages
                .first()
                .map(|m| m.text.as_str())
                .unwrap_or("");
            tx.execute(
                "INSERT INTO backlog_items (project_id, id, title, \"type\", state, who, \"by\", \
                 description, \"column\", position, origin) \
                 VALUES (?1, ?2, ?3, 'task', 'vazio', ?4, 'voce', ?5, 'Backlog', ?6, 'usuario')",
                params![target_project_id, item_id, effective_name, who, description, position],
            )?;
            for msg in &messages {
                tx.execute(
                    "INSERT INTO messages (project_id, from_agent, to_agent, text, created_at, item_id, activity, usage) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        target_project_id,
                        msg.from_agent,
                        msg.to_agent,
                        msg.text,
                        msg.created_at,
                        item_id,
                        msg.activity,
                        msg.usage
                    ],
                )?;
            }
            PromoteEphemeralResult {
                project_id: target_project_id,
                mode: "task".to_string(),
                channel_id: None,
                item_id: Some(item_id),
            }
        } else {
            let mut slug = String::new();
            let mut prev_hyphen = true;
            for ch in effective_name.chars() {
                let lower = ch.to_ascii_lowercase();
                if lower.is_ascii_alphanumeric() {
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
            if slug.chars().count() < 2 {
                slug = "temp-channel".to_string();
            }
            if slug.chars().count() > CHANNEL_NAME_MAX_CHARS {
                slug = slug.chars().take(CHANNEL_NAME_MAX_CHARS).collect();
            }
            let final_slug = unique_channel_name(&tx, target_project_id, &slug)?;
            let member_ids: Vec<String> = room.members.iter().map(|m| m.agent_id.clone()).collect();
            let members_json = serde_json::to_string(&member_ids).unwrap_or_else(|_| "[]".into());
            tx.execute(
                "INSERT INTO channels (project_id, name, members, instructions) VALUES (?1, ?2, ?3, ?4)",
                params![target_project_id, final_slug, members_json, room.instructions],
            )?;
            let channel_id = tx.last_insert_rowid();
            for msg in &messages {
                tx.execute(
                    "INSERT INTO messages (project_id, from_agent, to_agent, text, created_at, channel_id, activity, usage) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        target_project_id,
                        msg.from_agent,
                        msg.to_agent,
                        msg.text,
                        msg.created_at,
                        channel_id,
                        msg.activity,
                        msg.usage
                    ],
                )?;
            }
            PromoteEphemeralResult {
                project_id: target_project_id,
                mode: "channel".to_string(),
                channel_id: Some(channel_id),
                item_id: None,
            }
        };

        tx.execute("DELETE FROM ephemeral_rooms WHERE id = ?1", [room_id])?;
        tx.execute("DELETE FROM settings WHERE key = ?1", [concluded_key(room_id)])?;
        tx.commit()?;
        Ok(result)
    }

}

#[cfg(test)]
#[path = "../../tests/db_ephemeral_tests.rs"]
mod tests;
