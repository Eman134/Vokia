use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::connection::Db;
use super::error::DbError;

const NOW_MS_SQL: &str = "CAST(unixepoch('subsec') * 1000 AS INTEGER)";
const IN_REVIEW_COLUMN: &str = "In review";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InboxKind {
    Review,
    Error,
}

impl InboxKind {
    fn as_str(self) -> &'static str {
        match self {
            InboxKind::Review => "review",
            InboxKind::Error => "error",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InboxAck {
    pub project_id: i64,
    pub kind: InboxKind,
    pub reference: String,
    pub detail: String,
    pub acked_at: i64,
}

impl Db {
    // `reference` é o id do card (review) ou o horário da mensagem (error, com o texto em `detail`).
    pub fn ack_inbox_item(
        &self,
        project_id: i64,
        kind: InboxKind,
        reference: &str,
        detail: &str,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        let exists: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM projects WHERE id = ?1)",
            [project_id],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(DbError::ProjectNotFound(project_id));
        }
        conn.execute(
            &format!(
                "INSERT OR IGNORE INTO inbox_acks(project_id, kind, reference, detail, acked_at) \
                 VALUES (?1, ?2, ?3, ?4, {NOW_MS_SQL})"
            ),
            params![project_id, kind.as_str(), reference, detail],
        )?;
        Ok(())
    }

    pub fn list_inbox_acks(&self, project_id: Option<i64>) -> Result<Vec<InboxAck>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT project_id, kind, reference, detail, acked_at FROM inbox_acks \
             WHERE (?1 IS NULL OR project_id = ?1) ORDER BY acked_at",
        )?;
        let rows = stmt.query_map([project_id], |row| {
            let kind: String = row.get(1)?;
            Ok(InboxAck {
                project_id: row.get(0)?,
                kind: if kind == InboxKind::Review.as_str() { InboxKind::Review } else { InboxKind::Error },
                reference: row.get(2)?,
                detail: row.get(3)?,
                acked_at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // Erros lidos há mais de `retention_ms` somem do histórico; o aceite de um card morre quando ele sai de In review,
    // para que uma nova ida à revisão volte a aparecer na caixa de entrada.
    pub fn purge_inbox_acks(&self, retention_ms: i64) -> Result<usize, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let expired = format!(
            "kind = 'error' AND acked_at <= {NOW_MS_SQL} - ?1"
        );
        let mut purged = tx.execute(
            &format!(
                "DELETE FROM messages WHERE from_agent != 'user' AND EXISTS (\
                   SELECT 1 FROM inbox_acks a WHERE a.project_id = messages.project_id \
                   AND a.reference = CAST(messages.created_at AS TEXT) AND a.detail = messages.text \
                   AND a.{expired})"
            ),
            [retention_ms],
        )?;
        purged += tx.execute(&format!("DELETE FROM inbox_acks WHERE {expired}"), [retention_ms])?;
        purged += tx.execute(
            "DELETE FROM inbox_acks WHERE kind = 'review' AND NOT EXISTS (\
               SELECT 1 FROM backlog_items b WHERE b.project_id = inbox_acks.project_id \
               AND b.id = inbox_acks.reference AND b.\"column\" = ?1)",
            [IN_REVIEW_COLUMN],
        )?;
        tx.commit()?;
        Ok(purged)
    }
}
