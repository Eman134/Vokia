use rusqlite::{params, OptionalExtension};

use super::connection::Db;
use super::error::DbError;
use crate::events::USER_SPEAKER;

pub struct TurnExchange {
    pub prompt: Option<String>,
    pub response: Option<String>,
}

impl Db {
    // O turno não guarda a conversa que o originou: o pedido é a última mensagem recebida pelo agente (ou dita
    // pelo usuário) até o instante da gravação, e a resposta é a primeira mensagem do agente depois dele.
    pub fn turn_exchange(&self, project_id: i64, agent: &str, at: i64) -> Result<TurnExchange, DbError> {
        let conn = self.conn()?;
        let prompt = conn
            .query_row(
                "SELECT text FROM messages \
                 WHERE project_id = ?1 AND created_at <= ?3 AND (to_agent = ?2 OR from_agent = ?4) \
                 ORDER BY id DESC LIMIT 1",
                params![project_id, agent, at, USER_SPEAKER],
                |row| row.get(0),
            )
            .optional()?;
        let response = conn
            .query_row(
                "SELECT text FROM messages \
                 WHERE project_id = ?1 AND from_agent = ?2 AND created_at >= ?3 \
                 ORDER BY id LIMIT 1",
                params![project_id, agent, at],
                |row| row.get(0),
            )
            .optional()?;
        Ok(TurnExchange { prompt, response })
    }
}
