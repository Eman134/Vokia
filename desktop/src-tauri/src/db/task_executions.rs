use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;

use super::backlog::{plan_stage_number, ensure_project};
use super::connection::Db;
use super::error::DbError;

pub const OUTCOME_DONE: &str = "concluida";
pub const OUTCOME_STOPPED: &str = "parada";
pub const OUTCOME_FAILED: &str = "falhou";

const IN_PROGRESS_COLUMN: &str = "In progress";
const IN_REVIEW_COLUMN: &str = "In review";
const DONE_COLUMN: &str = "Done";

const EXECUTION_COLUMNS: &str = "id, project_id, item_id, started_at, ended_at, outcome, pause_requested, error";

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskExecution {
    pub id: i64,
    pub project_id: i64,
    pub item_id: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub outcome: Option<String>,
    pub pause_requested: bool,
    pub error: Option<String>,
}

fn execution_from_row(row: &Row<'_>) -> rusqlite::Result<TaskExecution> {
    Ok(TaskExecution {
        id: row.get(0)?,
        project_id: row.get(1)?,
        item_id: row.get(2)?,
        started_at: row.get(3)?,
        ended_at: row.get(4)?,
        outcome: row.get(5)?,
        pause_requested: row.get(6)?,
        error: row.get(7)?,
    })
}

fn open_execution(conn: &Connection, project_id: i64, item_id: &str) -> Result<Option<TaskExecution>, DbError> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {EXECUTION_COLUMNS} FROM task_executions \
                 WHERE project_id = ?1 AND item_id = ?2 AND ended_at IS NULL ORDER BY id DESC LIMIT 1"
            ),
            params![project_id, item_id],
            execution_from_row,
        )
        .optional()?)
}

// Etapa de plano faz parte da execução do card pai; só o card raiz abre execução própria.
fn is_execution_root(item_id: &str, parent: Option<&str>) -> bool {
    parent.is_none_or(|parent| plan_stage_number(parent, item_id).is_none())
}

impl Db {
    pub fn current_execution(&self, project_id: i64, item_id: &str) -> Result<Option<TaskExecution>, DbError> {
        let conn = self.read_conn()?;
        open_execution(&conn, project_id, item_id)
    }

    pub fn task_execution(&self, project_id: i64, id: i64) -> Result<TaskExecution, DbError> {
        let conn = self.read_conn()?;
        conn.query_row(
            &format!("SELECT {EXECUTION_COLUMNS} FROM task_executions WHERE project_id = ?1 AND id = ?2"),
            params![project_id, id],
            execution_from_row,
        )
        .optional()?
        .ok_or(DbError::TaskExecutionNotFound(id.to_string()))
    }

    pub fn executions_of(&self, project_id: i64, item_id: &str) -> Result<Vec<TaskExecution>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT {EXECUTION_COLUMNS} FROM task_executions WHERE project_id = ?1 AND item_id = ?2 ORDER BY id"
        ))?;
        let rows = statement.query_map(params![project_id, item_id], execution_from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn open_executions(&self, project_id: i64) -> Result<Vec<TaskExecution>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT {EXECUTION_COLUMNS} FROM task_executions WHERE project_id = ?1 AND ended_at IS NULL ORDER BY id"
        ))?;
        let rows = statement.query_map([project_id], execution_from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn set_execution_pause(&self, project_id: i64, item_id: &str, requested: bool) -> Result<TaskExecution, DbError> {
        let conn = self.conn()?;
        let execution = open_execution(&conn, project_id, item_id)?
            .ok_or_else(|| DbError::TaskExecutionNotFound(item_id.to_string()))?;
        conn.execute(
            "UPDATE task_executions SET pause_requested = ?2 WHERE id = ?1",
            params![execution.id, requested],
        )?;
        Ok(TaskExecution { pause_requested: requested, ..execution })
    }

    pub fn is_execution_paused(&self, project_id: i64, item_id: &str) -> Result<bool, DbError> {
        let conn = self.read_conn()?;
        Ok(open_execution(&conn, project_id, item_id)?.is_some_and(|execution| execution.pause_requested))
    }

    // O erro fica na execução aberta; quando o card sai de andamento, ela fecha como falha em vez de parada.
    pub fn mark_execution_error(&self, project_id: i64, item_id: &str, error: &str) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE task_executions SET error = ?3 WHERE project_id = ?1 AND item_id = ?2 AND ended_at IS NULL",
            params![project_id, item_id, error],
        )?;
        Ok(())
    }

    // A coluna do card é a fonte da verdade: In progress/In review mantém a execução aberta; sair dela fecha.
    // Devolve os cards cuja execução abriu ou fechou, para a tela receber o card atualizado.
    pub fn sync_task_executions(&self, project_id: i64, now: i64) -> Result<Vec<String>, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let mut statement = tx.prepare_cached(
            "SELECT id, parent, \"column\", cycle_started_at FROM backlog_items \
             WHERE project_id = ?1 AND archived_at IS NULL AND \"column\" IN (?2, ?3)",
        )?;
        let active: Vec<(String, Option<i64>)> = statement
            .query_map(params![project_id, IN_PROGRESS_COLUMN, IN_REVIEW_COLUMN], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<i64>>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .filter(|(id, parent, _)| is_execution_root(id, parent.as_deref()))
            .map(|(id, _, started)| (id, started))
            .collect();
        drop(statement);
        let mut statement = tx.prepare_cached(
            "SELECT e.id, e.item_id, e.error, b.\"column\" FROM task_executions e \
             LEFT JOIN backlog_items b ON b.project_id = e.project_id AND b.id = e.item_id \
             WHERE e.project_id = ?1 AND e.ended_at IS NULL",
        )?;
        let open: Vec<(i64, String, Option<String>, Option<String>)> = statement
            .query_map([project_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(statement);
        let mut touched = Vec::new();
        for (id, item_id, error, column) in &open {
            if active.iter().any(|(active_id, _)| active_id == item_id) {
                continue;
            }
            let outcome = match (column.as_deref(), error) {
                (Some(DONE_COLUMN), _) => OUTCOME_DONE,
                (_, Some(_)) => OUTCOME_FAILED,
                _ => OUTCOME_STOPPED,
            };
            tx.execute(
                "UPDATE task_executions SET ended_at = ?2, outcome = ?3, pause_requested = 0 WHERE id = ?1",
                params![id, now, outcome],
            )?;
            touched.push(item_id.clone());
        }
        for (item_id, cycle_started_at) in active {
            if open.iter().any(|(_, open_id, _, _)| *open_id == item_id) {
                continue;
            }
            // O ciclo pode ter começado antes de uma execução anterior fechar: a nova nunca começa antes do fim dela.
            let last_end: Option<i64> = tx
                .query_row(
                    "SELECT MAX(ended_at) FROM task_executions WHERE project_id = ?1 AND item_id = ?2",
                    params![project_id, item_id],
                    |row| row.get(0),
                )
                .optional()?
                .flatten();
            let started_at = cycle_started_at.unwrap_or(now).max(last_end.unwrap_or(i64::MIN)).min(now);
            tx.execute(
                "INSERT INTO task_executions(project_id, item_id, started_at) VALUES (?1, ?2, ?3)",
                params![project_id, item_id, started_at],
            )?;
            touched.push(item_id);
        }
        tx.commit()?;
        Ok(touched)
    }
}

#[cfg(test)]
#[path = "../../tests/task_executions_db_tests.rs"]
mod tests;
