use rusqlite::{params, OptionalExtension};

use super::cards::{find_card, push_card_activity};
use super::constants::{CLOSERS, DONE_COLUMN, IN_PROGRESS_COLUMN, IN_REVIEW_COLUMN, LINKED_PLAN, PROPOSED_PLAN};
use super::labels::{running_tags, write_tags};
use super::model::{BacklogItem, ItemPlanInput, LinkedPlan};
use super::plan_cards::{ensure_stage_owners, plan_leader_id, refresh_parent_of};
use super::plan_stages::plan_stage_number;
use super::plans::write_item_plan;
use super::rows::ensure_project;
use super::super::connection::Db;
use super::super::conversation_reads::{record_read, ConversationKind};
use super::super::error::DbError;

impl Db {

    pub(super) fn clear_child_review_gates(
        tx: &rusqlite::Transaction<'_>,
        project_id: i64,
        parent_id: &str,
    ) -> Result<(), DbError> {
        // Limpa apenas a flag de review_gate: nunca rebaixa etapas concluídas ('In review') de volta para 'Ready',
        // pois 'In review' é a coluna de conclusão de micro-tasks sincronizada com artifact_criteria.
        tx.execute(
            "UPDATE backlog_items
             SET review_gate = 0
             WHERE project_id = ?1 AND parent = ?2 AND review_gate != 0",
            params![project_id, parent_id],
        )?;
        Ok(())
    }

    // Card passa para In progress ou In review por ação do app (fim do fluxo, devolução); Done só por close_card.
    pub fn advance_card(&self, project_id: i64, id: &str, column: &str) -> Result<(), DbError> {
        if column != IN_PROGRESS_COLUMN && column != IN_REVIEW_COLUMN {
            return Err(DbError::ColumnNotMovable(column.to_string()));
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let changed = tx.execute(
            "UPDATE backlog_items SET \"column\" = ?3, \
                cycle_started_at = CASE WHEN ?3 = ?4 THEN CAST(unixepoch('subsec') * 1000 AS INTEGER) \
                    ELSE cycle_started_at END \
             WHERE project_id = ?1 AND id = ?2",
            params![project_id, id, column, IN_PROGRESS_COLUMN],
        )?;
        if changed == 0 {
            return Err(DbError::BacklogItemNotFound(id.to_string()));
        }
        refresh_parent_of(&tx, project_id, id)?;
        tx.commit()?;
        Ok(())
    }

    // Início da execução de um card ou etapa: vai para In progress, aprova plano proposto se houver e troca as etiquetas.
    // Repetir não grava nada; card em revisão ou concluído não volta para In progress por start_card (só por reopen_card/devolução).
    pub fn start_card(&self, project_id: i64, id: &str) -> Result<(), DbError> {
        let item = self.read_card(project_id, id)?;
        if matches!(item.column.as_deref(), Some(DONE_COLUMN | IN_REVIEW_COLUMN)) {
            return Ok(());
        }
        let _ = self.approve_proposed_plan(project_id, id);
        if let Ok(conn) = self.conn() {
            let leader = plan_leader_id(&conn);
            let _ = ensure_stage_owners(&conn, project_id, id, &leader);
        }
        let tags = running_tags(&item.tags);
        if item.column.as_deref() != Some(IN_PROGRESS_COLUMN) {
            self.advance_card(project_id, id, IN_PROGRESS_COLUMN)?;
        }
        if tags != item.tags {
            let conn = self.conn()?;
            write_tags(&conn, project_id, id, &tags)?;
        }
        Ok(())
    }

    // Aprova e vincula automaticamente um plano proposto quando o card é iniciado ou colocado em andamento.
    pub fn approve_proposed_plan(&self, project_id: i64, item_id: &str) -> Result<bool, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let current: Option<(String, Option<String>, Option<String>)> = tx
            .query_row(
                "SELECT state, text, agent FROM item_plans WHERE project_id = ?1 AND item_id = ?2",
                params![project_id, item_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some((state, proposal, agent)) = current else {
            return Ok(false);
        };
        if state != PROPOSED_PLAN {
            return Ok(false);
        }
        let item = find_card(&tx, project_id, item_id)?;
        let plan = ItemPlanInput {
            state: LINKED_PLAN.to_string(),
            proposal,
            plan: Some(LinkedPlan {
                id: item_id.to_string(),
                name: item.title.clone(),
                meta: item.estimate.clone().unwrap_or_default(),
            }),
            agent,
            public_id: item.public_id.clone(),
        };
        write_item_plan(&tx, project_id, item_id, &plan)?;
        Self::clear_child_review_gates(&tx, project_id, item_id)?;
        tx.commit()?;
        Ok(true)
    }

    // Conclui o card: Done com quem concluiu (o usuário, ou a validação automática).
    pub fn close_card(&self, project_id: i64, id: &str, closed_by: &str) -> Result<(), DbError> {
        if !CLOSERS.contains(&closed_by) {
            return Err(DbError::InvalidClosedBy(closed_by.to_string()));
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let changed = tx.execute(
            "UPDATE backlog_items SET \"column\" = ?3, closed_by = ?4, \
                closed_at = CASE \
                    WHEN \"column\" = ?3 AND closed_at IS NOT NULL THEN closed_at \
                    ELSE CAST(unixepoch('subsec') * 1000 AS INTEGER) \
                END \
             WHERE project_id = ?1 AND id = ?2",
            params![project_id, id, DONE_COLUMN, closed_by],
        )?;
        if changed == 0 {
            return Err(DbError::BacklogItemNotFound(id.to_string()));
        }
        record_read(&tx, Some(project_id), ConversationKind::Thread, id, None)?;
        refresh_parent_of(&tx, project_id, id)?;
        tx.commit()?;
        Ok(())
    }

    // Reabre o card devolvido pelo usuário: volta a In progress, sem quem concluiu e com as tentativas zeradas.
    pub fn reopen_card(&self, project_id: i64, id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let changed = tx.execute(
            "UPDATE backlog_items SET \"column\" = ?3, closed_by = NULL, closed_at = NULL, auto_attempts = 0, \
                cycle_started_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) \
             WHERE project_id = ?1 AND id = ?2",
            params![project_id, id, IN_PROGRESS_COLUMN],
        )?;
        if changed == 0 {
            return Err(DbError::BacklogItemNotFound(id.to_string()));
        }
        refresh_parent_of(&tx, project_id, id)?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_review_gate(&self, project_id: i64, stage_id: &str, enabled: bool) -> Result<BacklogItem, DbError> {
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let stage = find_card(&conn, project_id, stage_id)?;
        let is_stage = stage
            .parent
            .as_deref()
            .is_some_and(|parent| plan_stage_number(parent, stage_id).is_some());
        if !is_stage {
            return Err(DbError::NotPlanStage(stage_id.to_string()));
        }
        conn.execute(
            "UPDATE backlog_items SET review_gate = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, stage_id, enabled],
        )?;
        Ok(BacklogItem { review_gate: enabled, ..stage })
    }

    pub fn bump_auto_attempts(&self, project_id: i64, id: &str) -> Result<i64, DbError> {
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        conn.query_row(
            "UPDATE backlog_items SET auto_attempts = auto_attempts + 1 \
             WHERE project_id = ?1 AND id = ?2 RETURNING auto_attempts",
            params![project_id, id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| DbError::BacklogItemNotFound(id.to_string()))
    }

    pub fn add_card_activity(&self, project_id: i64, id: &str, text: &str) -> Result<(), DbError> {
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        push_card_activity(&conn, project_id, id, text.to_string())
    }
}
