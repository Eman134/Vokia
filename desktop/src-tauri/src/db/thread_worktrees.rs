use rusqlite::{params, OptionalExtension};

use super::connection::Db;
use super::error::DbError;
use super::messages::GENERAL_CHANNEL_ID;

// Guardado na tabela de ajustes: vale para as delegações e retomadas da mesma conversa.
const KEY_PREFIX: &str = "thread_worktree:";

// Conversa de um projeto: o card, quando há um, ou o canal.
#[derive(Clone, Copy)]
pub struct ThreadScope<'a> {
    pub project_id: i64,
    pub item_id: Option<&'a str>,
    pub channel_id: Option<i64>,
}

impl ThreadScope<'_> {
    fn key(&self) -> String {
        let prefix = project_prefix(self.project_id);
        match self.item_id {
            Some(item) => format!("{prefix}item:{item}"),
            // Sem canal nem card o pedido é do #geral.
            None => format!("{prefix}channel:{}", self.channel_id.unwrap_or(GENERAL_CHANNEL_ID)),
        }
    }
}

pub(super) fn project_prefix(project_id: i64) -> String {
    format!("{KEY_PREFIX}{project_id}:")
}

impl Db {
    pub fn thread_worktree(&self, scope: ThreadScope<'_>) -> Result<Option<String>, DbError> {
        Ok(self
            .conn()?
            .query_row("SELECT value FROM settings WHERE key = ?1", [scope.key()], |row| row.get(0))
            .optional()?)
    }

    // Caminho vazio volta a conversa para a pasta que a política do projeto escolher.
    pub fn set_thread_worktree(&self, scope: ThreadScope<'_>, path: &str) -> Result<(), DbError> {
        let conn = self.conn()?;
        if path.is_empty() {
            conn.execute("DELETE FROM settings WHERE key = ?1", [scope.key()])?;
        } else {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![scope.key(), path],
            )?;
        }
        Ok(())
    }
}
