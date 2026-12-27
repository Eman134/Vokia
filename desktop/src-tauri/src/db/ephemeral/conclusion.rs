use super::{require_room, EphemeralRoom};
use crate::db::connection::Db;
use crate::db::conversation_reads::{record_read, ConversationKind};
use crate::db::error::DbError;

// Marca na tabela de ajustes, sem coluna na conversa.
const CONCLUDED_KEY_PREFIX: &str = "concluded_room:";

pub(super) fn concluded_key(room_id: &str) -> String {
    format!("{CONCLUDED_KEY_PREFIX}{room_id}")
}

pub(in crate::db) fn room_concluded_sql(room_id_column: &str) -> String {
    format!("EXISTS(SELECT 1 FROM settings WHERE key = '{CONCLUDED_KEY_PREFIX}' || {room_id_column})")
}

impl Db {
    // Conversa concluída deixa de ser temporária: a limpeza automática a apagaria da lista de concluídas.
    pub fn set_ephemeral_room_concluded(&self, room_id: &str, concluded: bool) -> Result<EphemeralRoom, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        require_room(&tx, room_id)?;
        if concluded {
            tx.execute("INSERT OR IGNORE INTO settings (key, value) VALUES (?1, '1')", [concluded_key(room_id)])?;
            tx.execute("UPDATE ephemeral_rooms SET is_temporary = 0, auto_cleanup_hours = NULL WHERE id = ?1", [room_id])?;
            record_read(&tx, None, ConversationKind::Room, room_id, None)?;
        } else {
            tx.execute("DELETE FROM settings WHERE key = ?1", [concluded_key(room_id)])?;
        }
        let room = require_room(&tx, room_id)?;
        tx.commit()?;
        Ok(room)
    }
}
