use rusqlite::{params, Row, Transaction};
use serde::Serialize;
use serde_json::Value;

use super::connection::Db;
use super::error::DbError;

// Um envio do card na conversa: o último de cada execução segue vivo, os anteriores ficam como estavam.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskCardUpdate {
    pub id: i64,
    pub sent_at: i64,
    pub agent: String,
    pub moment: String,
    #[serde(skip)]
    pub criteria_done: i64,
    #[serde(skip)]
    pub stages_done: i64,
    pub face: Value,
}

fn update_from_row(row: &Row<'_>) -> rusqlite::Result<TaskCardUpdate> {
    let face: String = row.get(6)?;
    Ok(TaskCardUpdate {
        id: row.get(0)?,
        sent_at: row.get(1)?,
        agent: row.get(2)?,
        moment: row.get(3)?,
        criteria_done: row.get(4)?,
        stages_done: row.get(5)?,
        face: serde_json::from_str(&face)
            .map_err(|error| rusqlite::Error::FromSqlConversionFailure(6, rusqlite::types::Type::Text, Box::new(error)))?,
    })
}

// Conversa limpa: os cards antigos saem com as mensagens; o último de cada execução ainda mostra o estado da task.
pub(super) fn clear_old_updates(tx: &Transaction, project_id: i64, item_id: Option<&str>) -> rusqlite::Result<()> {
    tx.execute(
        "DELETE FROM task_card_updates
         WHERE execution_id IN (SELECT id FROM task_executions WHERE project_id = ?1 AND (?2 IS NULL OR item_id = ?2))
           AND id NOT IN (SELECT MAX(id) FROM task_card_updates GROUP BY execution_id)",
        params![project_id, item_id],
    )?;
    Ok(())
}

impl Db {
    pub fn task_card_updates(&self, execution_id: i64) -> Result<Vec<TaskCardUpdate>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(
            "SELECT id, sent_at, agent, moment, criteria_done, stages_done, face
             FROM task_card_updates WHERE execution_id = ?1 ORDER BY id",
        )?;
        let rows = statement.query_map([execution_id], update_from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // O id do envio recebido é ignorado: quem grava é o banco.
    pub fn insert_task_card_update(&self, execution_id: i64, update: &TaskCardUpdate) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO task_card_updates(execution_id, sent_at, agent, moment, criteria_done, stages_done, face)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                execution_id,
                update.sent_at,
                update.agent,
                update.moment,
                update.criteria_done,
                update.stages_done,
                update.face.to_string()
            ],
        )?;
        Ok(())
    }

    pub fn refresh_task_card_update(&self, id: i64, agent: &str, face: &Value) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE task_card_updates SET agent = ?2, face = ?3 WHERE id = ?1",
            params![id, agent, face.to_string()],
        )?;
        Ok(())
    }
}
