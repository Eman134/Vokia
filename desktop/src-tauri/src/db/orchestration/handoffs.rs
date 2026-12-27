use rusqlite::params;

use crate::orchestration::stages::STAGE_RUNNING;

use super::checks::{check_bounds, check_one_of};
use super::constants::{EDGE_ACTION_VALUES, MOVEMENTS_MIN_LIMIT, REQUEST_KIND_VALUES, RETURN_COUNT};
use super::drafts::HandoffDraft;
use super::model::{Handoff, RoutingOutcome};
use super::queries::ensure_project;
use super::rows::handoff_from_row;
use super::sql::{HANDOFF_COLUMNS, STAGE_UPSERT_SQL};
use super::super::backlog::sync_plan_stage;
use super::super::connection::Db;
use super::super::error::DbError;

impl Db {

    pub fn record_handoff(&self, project_id: i64, draft: &HandoffDraft) -> Result<(), DbError> {
        check_one_of("action", &draft.action, EDGE_ACTION_VALUES)?;
        check_one_of("kind", &draft.kind, REQUEST_KIND_VALUES)?;
        check_bounds(&RETURN_COUNT, draft.return_count)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        tx.execute(
            "INSERT INTO orch_handoffs (project_id, run_id, from_agent, to_agent, from_layer, to_layer, \
                action, kind, item_id, return_count, message_id, event, edge_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                project_id,
                draft.run_id,
                draft.from_agent,
                draft.to_agent,
                draft.from_layer,
                draft.to_layer,
                draft.action,
                draft.kind,
                draft.item_id,
                draft.return_count,
                draft.message_id,
                draft.event,
                draft.edge_id
            ],
        )?;
        // A passagem é o movimento da task: quem recebe passa a segurar a etapa.
        if let Some(item_id) = draft.item_id.as_deref() {
            tx.execute(
                STAGE_UPSERT_SQL,
                params![project_id, item_id, draft.to_agent, draft.to_layer, draft.edge_id],
            )?;
            sync_plan_stage(&tx, project_id, item_id, STAGE_RUNNING)?;
        }
        tx.commit()?;
        Ok(())
    }

    // Passagens da ligação neste card desde que ele entrou em In progress pela última vez (devolver zera a contagem).
    pub fn count_edge_passages(
        &self,
        project_id: i64,
        item_id: &str,
        edge_id: i64,
    ) -> Result<i64, DbError> {
        let conn = self.read_conn()?;
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM orch_handoffs \
             WHERE project_id = ?1 AND item_id = ?2 AND edge_id = ?3 \
               AND created_at >= COALESCE((SELECT cycle_started_at FROM backlog_items \
                                           WHERE project_id = ?1 AND id = ?2), 0)",
            params![project_id, item_id, edge_id],
            |row| row.get(0),
        )?)
    }

    // Devoluções do card desde que ele entrou em In progress pela última vez: o histórico que sobe o modelo da etapa.
    pub fn count_item_returns(&self, project_id: i64, item_id: &str, action: &str) -> Result<i64, DbError> {
        let conn = self.read_conn()?;
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM orch_handoffs              WHERE project_id = ?1 AND item_id = ?2 AND action = ?3                AND created_at >= COALESCE((SELECT cycle_started_at FROM backlog_items                                            WHERE project_id = ?1 AND id = ?2), 0)",
            params![project_id, item_id, action],
            |row| row.get(0),
        )?)
    }

    // Por (classe, nível) de roteamento: quantos cards passaram por ele e quantos tiveram devolução depois.
    pub fn routing_outcomes(&self, action: &str) -> Result<Vec<RoutingOutcome>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(
            "SELECT json_extract(e.payload_json, '$.class'), json_extract(e.payload_json, '$.tier'),                     COUNT(DISTINCT e.item_id),                     COUNT(DISTINCT CASE WHEN EXISTS (                         SELECT 1 FROM orch_handoffs h                         WHERE h.project_id = e.project_id AND h.item_id = e.item_id                           AND h.action = ?1 AND h.created_at >= e.created_at)                         THEN e.item_id END)              FROM orchestration_events e              WHERE e.event_type = 'step_routed' AND e.item_id IS NOT NULL              GROUP BY 1, 2",
        )?;
        let rows = statement.query_map(params![action], |row| {
            Ok(RoutingOutcome {
                class: row.get(0)?,
                tier: row.get(1)?,
                cards: row.get(2)?,
                returned: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn list_movements(&self, project_id: i64, limit: i64) -> Result<Vec<Handoff>, DbError> {
        if limit < MOVEMENTS_MIN_LIMIT {
            return Err(DbError::InvalidOrchestrationField {
                field: "limit",
                value: limit.to_string(),
            });
        }
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT {HANDOFF_COLUMNS} FROM orch_handoffs WHERE project_id = ?1 ORDER BY id DESC LIMIT ?2"
        ))?;
        let rows = statement.query_map(params![project_id, limit], handoff_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
