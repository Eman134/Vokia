use rusqlite::{params, Connection, OptionalExtension};

use crate::orchestration::stages::{STAGE_DONE, STAGE_RUNNING};

use super::checks::check_one_of;
use super::constants::{FLOW_MODE_VALUES, STAGE_STATE_VALUES};
use super::model::TaskStage;
use super::queries::{active_project_id, ensure_project};
use super::rows::stage_from_row;
use super::sql::{NOW_MS_SQL, STAGE_COLUMNS, STAGE_UPSERT_SQL};
use super::super::backlog::sync_plan_stage;
use super::super::connection::Db;
use super::super::error::DbError;

// Mesma transição de set_task_stage_state, para quem já está dentro de uma transação.
pub(in crate::db) fn transition_stage(conn: &Connection, project_id: i64, item_id: &str, state: &str) -> Result<(), DbError> {
    write_stage_state(conn, project_id, item_id, state)?;
    sync_plan_stage(conn, project_id, item_id, state)
}

pub(in crate::db) fn write_stage_state(conn: &Connection, project_id: i64, item_id: &str, state: &str) -> rusqlite::Result<()> {
    conn.execute(
        &format!(
            "UPDATE orch_task_stages SET state = ?3, updated_at = {NOW_MS_SQL} \
             WHERE project_id = ?1 AND item_id = ?2"
        ),
        params![project_id, item_id, state],
    )?;
    Ok(())
}

// Só a etapa concluída volta a andar: aguardando e escalada continuam esperando quem as resolve.
pub(in crate::db) fn reopen_finished_stage(conn: &Connection, project_id: i64, item_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        &format!(
            "UPDATE orch_task_stages SET state = ?3, updated_at = {NOW_MS_SQL} \
             WHERE project_id = ?1 AND item_id = ?2 AND state = ?4"
        ),
        params![project_id, item_id, STAGE_RUNNING, STAGE_DONE],
    )?;
    Ok(())
}

// Etapa devolvida a Backlog ou Ready não começou: a linha da task sai junto com camada e tentativas.
pub(in crate::db) fn forget_stage(conn: &Connection, project_id: i64, item_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM orch_task_stages WHERE project_id = ?1 AND item_id = ?2",
        params![project_id, item_id],
    )?;
    Ok(())
}
impl Db {

    pub fn set_judge_full_flow(&self, team_id: &str, enabled: bool) -> Result<(), DbError> {
        let conn = self.conn()?;
        let pid = active_project_id(&conn)?.ok_or(DbError::NoSelectedProject)?;
        drop(conn);
        self.set_judge_full_flow_for_project(pid, team_id, enabled)
    }

    pub fn set_judge_full_flow_for_project(
        &self,
        project_id: i64,
        team_id: &str,
        enabled: bool,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        let changed = conn.execute(
            "UPDATE orch_teams SET judge_full_flow = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, team_id, i64::from(enabled)],
        )?;
        if changed == 0 {
            return Err(DbError::TeamNotFound(team_id.to_string()));
        }
        Ok(())
    }

    // Grava o julgamento do líder na task. Pode chegar antes da primeira passagem: a linha nasce sem camada.
    pub fn set_task_flow_mode(
        &self,
        project_id: i64,
        item_id: &str,
        leader: &str,
        mode: &str,
    ) -> Result<(), DbError> {
        check_one_of("flow_mode", mode, FLOW_MODE_VALUES)?;
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        conn.execute(
            &format!(
                "INSERT INTO orch_task_stages (project_id, item_id, agent, state, retries, updated_at, flow_mode) \
                 VALUES (?1, ?2, ?3, 'em_andamento', 0, {NOW_MS_SQL}, ?4) \
                 ON CONFLICT (project_id, item_id) DO UPDATE SET flow_mode = excluded.flow_mode"
            ),
            params![project_id, item_id, leader, mode],
        )?;
        Ok(())
    }

    pub fn task_stage(&self, project_id: i64, item_id: &str) -> Result<Option<TaskStage>, DbError> {
        let conn = self.read_conn()?;
        Ok(conn
            .query_row(
                &format!(
                    "SELECT {STAGE_COLUMNS} FROM orch_task_stages WHERE project_id = ?1 AND item_id = ?2"
                ),
                params![project_id, item_id],
                stage_from_row,
            )
            .optional()?)
    }

    // Único ponto de transição da etapa: a linha da task, o card filho, o pai e o critério do artefato andam juntos.
    pub fn set_task_stage_state(
        &self,
        project_id: i64,
        item_id: &str,
        state: &str,
    ) -> Result<(), DbError> {
        check_one_of("state", state, STAGE_STATE_VALUES)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        transition_stage(&tx, project_id, item_id, state)?;
        tx.commit()?;
        Ok(())
    }

    // Etapa de plano que começa sem passagem anterior: entra com a aresta e a camada de quem a recebe.
    pub fn start_plan_stage(
        &self,
        project_id: i64,
        stage_id: &str,
        agent: &str,
        layer_id: &str,
        edge_id: Option<i64>,
    ) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        tx.execute(
            STAGE_UPSERT_SQL,
            params![project_id, stage_id, agent, layer_id, edge_id],
        )?;
        sync_plan_stage(&tx, project_id, stage_id, STAGE_RUNNING)?;
        tx.commit()?;
        Ok(())
    }

    // Reenvio ao nó da etapa: conta a tentativa e reinicia o relógio de parada.
    pub fn bump_task_stage_retry(&self, project_id: i64, item_id: &str) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            &format!(
                "UPDATE orch_task_stages SET retries = retries + 1, updated_at = {NOW_MS_SQL} \
                 WHERE project_id = ?1 AND item_id = ?2"
            ),
            params![project_id, item_id],
        )?;
        Ok(())
    }

    // Tasks em andamento e paradas há mais que `older_than_ms` (inclui etapas de plano sem `edge_id`).
    pub fn stalled_task_stages(&self, older_than_ms: i64) -> Result<Vec<TaskStage>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT {STAGE_COLUMNS} FROM orch_task_stages \
             WHERE state = 'em_andamento' AND updated_at <= {NOW_MS_SQL} - ?1 \
             ORDER BY updated_at"
        ))?;
        let rows = statement.query_map([older_than_ms], stage_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
