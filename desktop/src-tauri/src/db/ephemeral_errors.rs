use rusqlite::params;
use serde::Serialize;

use super::connection::Db;
use super::error::DbError;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralRoomError {
    pub room_id: String,
    pub message: String,
}

impl Db {
    // Sem mensagem, o aviso é dispensado.
    pub fn set_ephemeral_room_error(&self, room_id: &str, message: Option<&str>) -> Result<(), DbError> {
        let message = message.filter(|text| !text.trim().is_empty());
        self.conn()?.execute("UPDATE ephemeral_rooms SET last_error = ?2 WHERE id = ?1", params![room_id, message])?;
        Ok(())
    }

    pub fn list_ephemeral_room_errors(&self) -> Result<Vec<EphemeralRoomError>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt =
            conn.prepare_cached("SELECT id, last_error FROM ephemeral_rooms WHERE last_error IS NOT NULL ORDER BY id")?;
        let rows = stmt.query_map([], |row| Ok(EphemeralRoomError { room_id: row.get(0)?, message: row.get(1)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
