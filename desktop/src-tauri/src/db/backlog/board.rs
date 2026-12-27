use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};

use super::cards::{board_column, find_card, normalize_execution_style, parse_priority};
use super::constants::{BOARD_COLUMNS, CLOSED_BY_USER, DONE_COLUMN, IN_PROGRESS_COLUMN, MOVABLE_COLUMNS};
use super::edit_merge::merge_edit;
use super::model::{BacklogItem, BacklogSnapshot};
use super::plan_cards::{refresh_children, refresh_parent_of};
use super::plan_stages::sync_plan_stage_column;
use super::plans::validate_item;
use super::rows::{ensure_project, read_items, read_plans, upsert_item};
use super::super::connection::Db;
use super::super::conversation_reads::{record_read, ConversationKind};
use super::super::error::DbError;
use super::super::sprints::read_sprints;

fn write_item(conn: &Connection, project_id: i64, item: &BacklogItem) -> Result<(), DbError> {
    validate_item(item)?;
    upsert_item(conn, project_id, item)?;
    refresh_children(conn, project_id, &item.id)?;
    refresh_parent_of(conn, project_id, &item.id)?;
    Ok(())
}

impl Db {
    pub fn list_backlog(&self, project_id: i64) -> Result<BacklogSnapshot, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let items = read_items(&conn, project_id)?;
        let plans = read_plans(&conn, project_id)?;
        let sprints = read_sprints(&conn, project_id)?;
        Ok(BacklogSnapshot {
            items,
            plans,
            sprints,
        })
    }

    // Card do quadro (não arquivado) pelo id exato, sem carregar o backlog inteiro.
    pub fn active_card(&self, project_id: i64, id: &str) -> Result<Option<BacklogItem>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let is_active = conn
            .prepare_cached("SELECT 1 FROM backlog_items WHERE project_id = ?1 AND id = ?2 AND archived_at IS NULL")?
            .exists(params![project_id, id])?;
        if !is_active {
            return Ok(None);
        }
        find_card(&conn, project_id, id).map(Some)
    }

    // Id e id público dos cards do quadro, na ordem dele.
    pub fn active_card_keys(&self, project_id: i64) -> Result<Vec<(String, Option<String>)>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let mut statement = conn.prepare_cached(
            "SELECT id, public_id FROM backlog_items WHERE project_id = ?1 AND archived_at IS NULL ORDER BY position",
        )?;
        let rows = statement.query_map([project_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn read_card(&self, project_id: i64, id: &str) -> Result<BacklogItem, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        find_card(&conn, project_id, id)
    }

    pub fn save_backlog_item(&self, project_id: i64, item: &BacklogItem) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        write_item(&tx, project_id, item)?;
        tx.commit()?;
        Ok(())
    }

    // Card que o agente apagou enquanto a tela o editava não renasce.
    pub fn save_backlog_edit(&self, project_id: i64, base: &BacklogItem, edited: &BacklogItem) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let current = find_card(&tx, project_id, &edited.id)?;
        write_item(&tx, project_id, &merge_edit(&current, base, edited)?)?;
        tx.commit()?;
        Ok(())
    }

    // Devolve o id da etapa de plano movida, para quem avisa a tela levar a etapa junto.
    pub fn move_backlog_item(
        &self,
        project_id: i64,
        id: &str,
        column: &str,
    ) -> Result<Option<String>, DbError> {
        if !BOARD_COLUMNS.contains(&column) {
            return Err(DbError::InvalidBacklogColumn(column.to_string()));
        }
        if !MOVABLE_COLUMNS.contains(&column) {
            return Err(DbError::ColumnNotMovable(column.to_string()));
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let changed = tx.execute(
            "UPDATE backlog_items SET \"column\" = ?3, \
                closed_by = CASE WHEN ?3 = ?4 THEN ?5 ELSE NULL END, \
                closed_at = CASE \
                    WHEN ?3 = ?4 THEN COALESCE(CASE WHEN \"column\" = ?4 THEN closed_at ELSE NULL END, CAST(unixepoch('subsec') * 1000 AS INTEGER)) \
                    ELSE NULL \
                END \
             WHERE project_id = ?1 AND id = ?2",
            params![project_id, id, column, DONE_COLUMN, CLOSED_BY_USER],
        )?;
        if changed == 0 {
            return Err(DbError::BacklogItemNotFound(id.to_string()));
        }
        if column == DONE_COLUMN {
            record_read(&tx, Some(project_id), ConversationKind::Thread, id, None)?;
        }
        let stage = sync_plan_stage_column(&tx, project_id, id, column)?;
        refresh_parent_of(&tx, project_id, id)?;
        tx.commit()?;
        Ok(stage)
    }

    pub fn reorder_column_items(
        &self,
        project_id: i64,
        column: &str,
        item_ids: &[String],
    ) -> Result<(), DbError> {
        let column = board_column(column)?;
        let mut seen = HashSet::with_capacity(item_ids.len());
        for id in item_ids {
            if !seen.insert(id.as_str()) {
                return Err(DbError::InvalidBacklogReorder(format!(
                    "O card {id} está duplicado na reordenação."
                )));
            }
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        if item_ids.is_empty() {
            tx.commit()?;
            return Ok(());
        }
        let mut positions = Vec::with_capacity(item_ids.len());
        for id in item_ids {
            let row = tx
                .query_row(
                    "SELECT \"column\", archived_at, position FROM backlog_items \
                     WHERE project_id = ?1 AND id = ?2",
                    params![project_id, id],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, i64>(2)?,
                        ))
                    },
                )
                .optional()?
                .ok_or_else(|| DbError::BacklogItemNotFound(id.clone()))?;
            if row.1.is_some() || row.0 != column {
                return Err(DbError::InvalidBacklogReorder(format!(
                    "O card {id} não está ativo na coluna {column}."
                )));
            }
            positions.push(row.2);
        }
        // Preserva as posições existentes da coluna em ordem crescente para não reduzir MAX(position).
        positions.sort_unstable();
        let mut prev_pos = i64::MIN;
        for (id, pos) in item_ids.iter().zip(positions) {
            let target_pos = if pos <= prev_pos { prev_pos + 1 } else { pos };
            prev_pos = target_pos;
            tx.execute(
                "UPDATE backlog_items SET position = ?3 WHERE project_id = ?1 AND id = ?2",
                params![project_id, id, target_pos],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_item_priority(
        &self,
        project_id: i64,
        item_id: &str,
        priority: &str,
    ) -> Result<(), DbError> {
        let normalized = parse_priority(priority)?;
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let changed = conn.execute(
            "UPDATE backlog_items SET priority = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id, normalized],
        )?;
        if changed == 0 {
            return Err(DbError::BacklogItemNotFound(item_id.to_string()));
        }
        Ok(())
    }

    pub fn set_item_effort(
        &self,
        project_id: i64,
        item_id: &str,
        effort: Option<i64>,
    ) -> Result<(), DbError> {
        if let Some(value) = effort {
            if !matches!(value, 1 | 2 | 3 | 5 | 8 | 13) {
                return Err(DbError::BacklogItemData {
                    item_id: item_id.to_string(),
                    reason: format!(
                        "Esforço inválido ({value}). Use um valor Fibonacci: 1, 2, 3, 5, 8 ou 13."
                    ),
                });
            }
        }
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let changed = conn.execute(
            "UPDATE backlog_items SET effort = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id, effort],
        )?;
        if changed == 0 {
            return Err(DbError::BacklogItemNotFound(item_id.to_string()));
        }
        Ok(())
    }

    pub fn set_item_execution_style(
        &self,
        project_id: i64,
        item_id: &str,
        execution_style: Option<&str>,
    ) -> Result<(), DbError> {
        let normalized = normalize_execution_style(item_id, execution_style)?;
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let changed = conn.execute(
            "UPDATE backlog_items SET execution_style = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id, normalized],
        )?;
        if changed == 0 {
            return Err(DbError::BacklogItemNotFound(item_id.to_string()));
        }
        Ok(())
    }

    // Sem validação aqui: o comando recebe o modo como enum e só passa valores conhecidos.
    pub fn set_item_workspace_mode(
        &self,
        project_id: i64,
        item_id: &str,
        workspace_mode: Option<&str>,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let changed = conn.execute(
            "UPDATE backlog_items SET workspace_mode = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id, workspace_mode],
        )?;
        if changed == 0 {
            return Err(DbError::BacklogItemNotFound(item_id.to_string()));
        }
        Ok(())
    }

    pub fn execution_style_of(
        &self,
        project_id: i64,
        item_id: &str,
    ) -> Result<Option<String>, DbError> {
        let conn = self.read_conn()?;
        let raw: Option<Option<String>> = conn
            .query_row(
                "SELECT execution_style FROM backlog_items WHERE project_id = ?1 AND id = ?2",
                params![project_id, item_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(raw.flatten())
    }

    pub fn set_item_worktree(
        &self,
        project_id: i64,
        item_id: &str,
        worktree_path: Option<&str>,
        branch: Option<&str>,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let changed = conn.execute(
            "UPDATE backlog_items SET worktree_path = ?3, branch = ?4 WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id, worktree_path, branch],
        )?;
        if changed == 0 {
            return Err(DbError::BacklogItemNotFound(item_id.to_string()));
        }
        Ok(())
    }

    // Worktrees em uso por um líder, em todos os projetos: cards dele em In progress que já têm worktree.
    pub fn count_team_worktrees(&self, leader: &str) -> Result<i64, DbError> {
        let conn = self.read_conn()?;
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM backlog_items \
             WHERE who = ?1 AND \"column\" = ?2 AND worktree_path IS NOT NULL AND archived_at IS NULL",
            params![leader, IN_PROGRESS_COLUMN],
            |row| row.get(0),
        )?)
    }
}
