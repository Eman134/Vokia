use rusqlite::{params, Connection};

use super::error::DbError;

// Colunas de uma mensagem nova, já serializadas.
pub(super) struct MessageRow<'a> {
    pub(super) project_id: i64,
    pub(super) from: &'a str,
    pub(super) to: &'a str,
    pub(super) text: &'a str,
    pub(super) time: i64,
    pub(super) channel_id: Option<i64>,
    pub(super) item_id: Option<&'a str>,
    pub(super) activity: Option<String>,
    pub(super) request_proposal: Option<String>,
    pub(super) usage: Option<String>,
}

// Recebe a conexão para quem precisa gravar a mensagem junto de outra mudança, na mesma transação.
pub(super) fn insert_message_row(conn: &Connection, row: MessageRow<'_>) -> Result<(), DbError> {
    let inserted = conn.execute(
        "INSERT INTO messages(project_id, from_agent, to_agent, text, created_at, channel_id, item_id, activity, request_proposal, usage) \
         SELECT id, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10 FROM projects WHERE id = ?1",
        params![
            row.project_id,
            row.from,
            row.to,
            row.text,
            row.time,
            row.channel_id,
            row.item_id,
            row.activity,
            row.request_proposal,
            row.usage
        ],
    )?;
    if inserted == 0 {
        return Err(DbError::ProjectNotFound(row.project_id));
    }
    if let Some(card_id) = row.item_id {
        conn.execute(
            "UPDATE search_messages_fts SET item_id = ?2 WHERE rowid = ?1",
            params![conn.last_insert_rowid(), card_id],
        )?;
    }
    Ok(())
}
