use rusqlite::{params, Connection, OptionalExtension};

use crate::orchestration::stages::STAGE_DONE;

use super::constants::{DEFAULT_COLUMN, DONE_COLUMN, IN_PROGRESS_COLUMN, IN_REVIEW_COLUMN, READY_COLUMN};
use super::plan_cards::{parent_of, refresh_children};
use super::super::artifacts::{
    artifact_id,
    set_plan_criterion_done,
};
use super::super::error::DbError;
use super::super::orchestration::{forget_stage, reopen_finished_stage, write_stage_state};

// Etapa que terminou o trabalho: em revisão ou concluída.
pub fn is_stage_finished(column: &str) -> bool {
    column == IN_REVIEW_COLUMN || column == DONE_COLUMN
}

// Só Backlog e Ready ainda não começaram; daí em diante a etapa tem trabalho feito e não sai do plano.
pub fn is_unstarted(column: &str) -> bool {
    column == DEFAULT_COLUMN || column == READY_COLUMN
}

pub(crate) fn plan_stage_number(parent: &str, stage_id: &str) -> Option<u32> {
    let prefix = format!("{}.", artifact_id(parent));
    stage_id.strip_prefix(&prefix)?.parse().ok()
}

// Card pai e número do lote quando o card é etapa de um plano; outros cards devolvem None.
pub(in crate::db) fn plan_stage_of(conn: &Connection, project_id: i64, stage_id: &str) -> Result<Option<(String, u32)>, DbError> {
    Ok(parent_of(conn, project_id, stage_id)?
        .and_then(|parent| plan_stage_number(&parent, stage_id).map(|number| (parent, number))))
}

// Etapa movida no quadro: o critério do artefato e a linha da task seguem a coluna escolhida.
pub(super) fn sync_plan_stage_column(
    conn: &Connection,
    project_id: i64,
    stage_id: &str,
    column: &str,
) -> Result<Option<String>, DbError> {
    let Some((parent, number)) = plan_stage_of(conn, project_id, stage_id)? else {
        return Ok(None);
    };
    let finished = is_stage_finished(column);
    set_plan_criterion_done(conn, project_id, &parent, number, finished)?;
    if finished {
        write_stage_state(conn, project_id, stage_id, STAGE_DONE)?;
    } else if is_unstarted(column) {
        forget_stage(conn, project_id, stage_id)?;
    } else {
        reopen_finished_stage(conn, project_id, stage_id)?;
    }
    Ok(Some(stage_id.to_string()))
}

// Estado da etapa de um plano: o card filho e o critério do artefato seguem, e o pai acompanha as etapas.
// Chamado dentro da transação que grava a etapa, para que nenhuma das três partes fique para trás.
pub(in crate::db) fn sync_plan_stage(
    conn: &Connection,
    project_id: i64,
    stage_id: &str,
    stage_state: &str,
) -> Result<(), DbError> {
    let Some((parent, column)) = conn
        .query_row(
            "SELECT parent, \"column\" FROM backlog_items WHERE project_id = ?1 AND id = ?2",
            params![project_id, stage_id],
            |row| Ok((row.get::<_, Option<String>>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?
    else {
        return Ok(());
    };
    let Some(parent) = parent else {
        return Ok(());
    };
    let Some(number) = plan_stage_number(&parent, stage_id) else {
        return Ok(());
    };
    // Done é do usuário e da validação final: a etapa concluída não volta por um evento da task.
    if column == DONE_COLUMN {
        return Ok(());
    }
    let done = stage_state == STAGE_DONE;
    let stage_column = if done { IN_REVIEW_COLUMN } else { IN_PROGRESS_COLUMN };
    conn.execute(
        "UPDATE backlog_items SET \"column\" = ?3 WHERE project_id = ?1 AND id = ?2",
        params![project_id, stage_id, stage_column],
    )?;
    set_plan_criterion_done(conn, project_id, &parent, number, done)?;
    refresh_children(conn, project_id, &parent)?;
    sync_parent_column(conn, project_id, &parent)
}

// Pai em In review quando todas as etapas ativas estão em revisão; em In progress quando alguma está em andamento
// ou revisão. Uma etapa em Done ao lado de outras no Backlog só tira do lugar o pai que ainda não começou:
// um pai já em revisão não volta por causa de uma micro-task fechada.
pub(super) fn sync_parent_column(conn: &Connection, project_id: i64, parent: &str) -> Result<(), DbError> {
    let mut statement = conn.prepare_cached(
        "SELECT \"column\" FROM backlog_items WHERE project_id = ?1 AND parent = ?2 AND archived_at IS NULL",
    )?;
    let columns = statement
        .query_map(params![project_id, parent], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    let parent_column: String = conn.query_row(
        "SELECT \"column\" FROM backlog_items WHERE project_id = ?1 AND id = ?2",
        params![project_id, parent],
        |row| row.get(0),
    )?;
    if columns.is_empty() || parent_column == DONE_COLUMN {
        return Ok(());
    }
    let target = if columns
        .iter()
        .all(|column| column == IN_REVIEW_COLUMN || column == DONE_COLUMN)
    {
        IN_REVIEW_COLUMN
    } else if columns
        .iter()
        .any(|column| column == IN_PROGRESS_COLUMN || column == IN_REVIEW_COLUMN)
        || (is_unstarted(&parent_column) && columns.iter().any(|column| column == DONE_COLUMN))
    {
        IN_PROGRESS_COLUMN
    } else {
        return Ok(());
    };
    conn.execute(
        "UPDATE backlog_items SET \"column\" = ?3 WHERE project_id = ?1 AND id = ?2",
        params![project_id, parent, target],
    )?;
    Ok(())
}

pub(super) fn is_numbered_child(id: &str, prefix: &str) -> bool {
    id.strip_prefix(prefix)
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}
