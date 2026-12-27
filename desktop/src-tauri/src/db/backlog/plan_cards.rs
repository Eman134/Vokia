use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};

use crate::plan_proposal::{PlanDraft, PlanLot};

use super::cards::activity_entry;
use super::activity_texts::ActivityTexts;
use super::constants::{DEFAULT_COLUMN, DONE_COLUMN, IN_REVIEW_COLUMN, NEW_CARD_STATE, ORIGIN_AGENT, USER_OWNER};
use super::model::{BacklogItem, PlanCard, StoredPlanCard};
use super::plan_stages::{is_numbered_child, is_unstarted, sync_parent_column};
use super::rows::to_json;
use super::sql::{INSERT_PLAN_CARD_SQL, REFRESH_CHILDREN_SQL};
use super::super::artifacts::artifact_id;
use super::super::connection::Db;
use super::super::error::DbError;
use super::super::orchestration::read_snapshot;

pub(super) fn is_unallocated_owner(who: &str) -> bool {
    let trimmed = who.trim();
    trimmed.is_empty() || trimmed == USER_OWNER
}

pub(super) fn plan_leader_id(conn: &Connection) -> String {
    let snapshot = read_snapshot(conn).ok();
    crate::orchestration::snapshot::leader_of(snapshot.as_ref())
        .as_str()
        .to_string()
}

// Quem do lote vira o responsável da etapa; sem roteiro, segue o responsável do card ou o líder.
pub(super) fn stage_owner<'a>(item: &'a BacklogItem, lot: &'a PlanLot, leader: &'a str) -> &'a str {
    lot.who
        .as_deref()
        .map(str::trim)
        .filter(|who| !who.is_empty())
        .unwrap_or_else(|| {
            if is_unallocated_owner(&item.who) {
                leader
            } else {
                item.who.as_str()
            }
        })
}

impl Db {
    pub fn responsible_of(&self, item: &BacklogItem) -> Result<String, DbError> {
        if is_unallocated_owner(&item.who) {
            return Ok(plan_leader_id(&*self.read_conn()?));
        }
        Ok(item.who.clone())
    }
}

pub(super) fn ensure_stage_owners(
    conn: &Connection,
    project_id: i64,
    parent_id: &str,
    leader: &str,
) -> Result<(), DbError> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, who FROM backlog_items WHERE project_id = ?1 AND parent = ?2 AND archived_at IS NULL",
    )?;
    let children: Vec<(String, String)> = stmt
        .query_map(params![project_id, parent_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (child_id, child_who) in children {
        let effective = if is_unallocated_owner(&child_who) {
            conn.execute(
                "UPDATE backlog_items SET who = ?3 WHERE project_id = ?1 AND id = ?2",
                params![project_id, child_id, leader],
            )?;
            leader.to_string()
        } else {
            child_who
        };
        ensure_stage_owners(conn, project_id, &child_id, &effective)?;
    }
    Ok(())
}

pub(super) fn create_plan_cards(
    conn: &Connection,
    project_id: i64,
    item: &BacklogItem,
    author: Option<&str>,
    draft: &PlanDraft,
) -> Result<(), DbError> {
    let plan_id = artifact_id(&item.id);
    let author = author.unwrap_or(item.who.as_str());
    let leader = plan_leader_id(conn);
    for lot in &draft.lots {
        let stage = PlanCard {
            id: format!("{plan_id}.{}", lot.n),
            parent: &item.id,
            who: stage_owner(item, lot, &leader),
            title: &lot.title,
            description: Some(lot.meta.as_str()).filter(|meta| !meta.is_empty()),
        };
        insert_plan_card(conn, project_id, item, author, &stage)?;
        for (index, task) in lot.tasks.iter().enumerate() {
            let subtask = PlanCard {
                id: format!("{}.{}", stage.id, index + 1),
                parent: &stage.id,
                who: stage.who,
                title: task,
                description: None,
            };
            insert_plan_card(conn, project_id, item, author, &subtask)?;
        }
        refresh_children(conn, project_id, &stage.id)?;
    }
    refresh_children(conn, project_id, &item.id)?;
    Ok(())
}

pub(super) fn plan_children(conn: &Connection, project_id: i64, parent: &str) -> Result<Vec<StoredPlanCard>, DbError> {
    let mut statement = conn.prepare_cached(
        "SELECT id, title, \"column\", archived_at IS NOT NULL FROM backlog_items WHERE project_id = ?1 AND parent = ?2",
    )?;
    let rows = statement.query_map(params![project_id, parent], |row| {
        Ok(StoredPlanCard {
            id: row.get(0)?,
            title: row.get(1)?,
            column: row.get(2)?,
            archived: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub(super) fn archive_plan_card(conn: &Connection, project_id: i64, card: &StoredPlanCard) -> Result<(), DbError> {
    let children = plan_children(conn, project_id, &card.id)?;
    let started = std::iter::once(card)
        .chain(children.iter().filter(|child| !child.archived))
        .find(|candidate| !is_unstarted(&candidate.column));
    if let Some(started) = started {
        return Err(DbError::PlanStageStarted(started.id.clone()));
    }
    let now = Local::now().to_rfc3339();
    for id in std::iter::once(&card.id).chain(children.iter().map(|child| &child.id)) {
        conn.execute(
            "UPDATE backlog_items SET archived_at = ?3 WHERE project_id = ?1 AND id = ?2 AND archived_at IS NULL",
            params![project_id, id, now],
        )?;
    }
    Ok(())
}

// Mesmo id, mesma posição: título e descrição seguem o plano; o que sobra no banco é arquivado ou recusado.
pub(super) fn sync_plan_level(
    conn: &Connection,
    project_id: i64,
    item: &BacklogItem,
    author: &str,
    parent: &str,
    prefix: &str,
    wanted: &[PlanCard<'_>],
) -> Result<(), DbError> {
    let stored = plan_children(conn, project_id, parent)?;
    for card in wanted {
        if stored.iter().any(|existing| existing.id == card.id) {
            conn.execute(
                "UPDATE backlog_items SET title = ?3, description = ?4, who = ?5, archived_at = NULL \
                 WHERE project_id = ?1 AND id = ?2",
                params![project_id, card.id, card.title, card.description, card.who],
            )?;
        } else {
            insert_plan_card(conn, project_id, item, author, card)?;
        }
    }
    for existing in stored
        .iter()
        .filter(|existing| !existing.archived && is_numbered_child(&existing.id, prefix))
        .filter(|existing| !wanted.iter().any(|card| card.id == existing.id))
    {
        archive_plan_card(conn, project_id, existing)?;
    }
    refresh_children(conn, project_id, parent)?;
    Ok(())
}

// Cada item novo (lote ou tarefa) ganha o id de um card existente sob o mesmo prefixo: primeiro o de mesmo título; depois,
// para o que mudou de título, o card da mesma posição (só se nada saiu, ou se esse card ainda não começou); o resto recebe
// um id novo. O card que sobra sem item é o removido, e quem decide entre arquivar e recusar é sync_plan_level.
pub(super) fn assign_child_ids(prefix: &str, stored: &[StoredPlanCard], titles: &[&str]) -> Vec<String> {
    let owned: Vec<&StoredPlanCard> = stored.iter().filter(|card| is_numbered_child(&card.id, prefix)).collect();
    let mut assigned: Vec<Option<&str>> = vec![None; titles.len()];
    let is_free = |assigned: &[Option<&str>], id: &str| !assigned.contains(&Some(id));
    for (index, title) in titles.iter().enumerate() {
        let same_title = owned
            .iter()
            .filter(|card| is_free(&assigned, &card.id) && card.title.trim().eq_ignore_ascii_case(title.trim()))
            .min_by_key(|card| card.archived);
        assigned[index] = same_title.map(|card| card.id.as_str());
    }
    let removed = titles.len() < owned.iter().filter(|card| !card.archived).count();
    for index in 0..titles.len() {
        if assigned[index].is_some() {
            continue;
        }
        let position = format!("{prefix}{}", index + 1);
        let same_position = owned
            .iter()
            .find(|card| card.id == position && is_free(&assigned, &card.id))
            .filter(|card| !removed || is_unstarted(&card.column));
        assigned[index] = same_position.map(|card| card.id.as_str());
    }
    let mut last = owned
        .iter()
        .filter_map(|card| card.id.strip_prefix(prefix)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    assigned
        .into_iter()
        .map(|id| match id {
            Some(id) => id.to_string(),
            None => {
                last += 1;
                format!("{prefix}{last}")
            }
        })
        .collect()
}

pub(super) fn sync_plan_cards(
    conn: &Connection,
    project_id: i64,
    item: &BacklogItem,
    author: Option<&str>,
    draft: &PlanDraft,
) -> Result<(), DbError> {
    let plan_id = artifact_id(&item.id);
    let author = author.unwrap_or(item.who.as_str());
    let leader = plan_leader_id(conn);
    let stored = plan_children(conn, project_id, &item.id)?;
    let stage_prefix = format!("{plan_id}.");
    let stage_titles: Vec<&str> = draft.lots.iter().map(|lot| lot.title.as_str()).collect();
    let stage_ids = assign_child_ids(&stage_prefix, &stored, &stage_titles);
    let stages: Vec<PlanCard<'_>> = draft
        .lots
        .iter()
        .zip(stage_ids)
        .map(|(lot, id)| PlanCard {
            id,
            parent: &item.id,
            who: stage_owner(item, lot, &leader),
            title: &lot.title,
            description: Some(lot.meta.as_str()).filter(|meta| !meta.is_empty()),
        })
        .collect();
    sync_plan_level(conn, project_id, item, author, &item.id, &stage_prefix, &stages)?;
    for (stage, lot) in stages.iter().zip(&draft.lots) {
        let task_prefix = format!("{}.", stage.id);
        let task_titles: Vec<&str> = lot.tasks.iter().map(String::as_str).collect();
        let stored_tasks = plan_children(conn, project_id, &stage.id)?;
        let task_ids = assign_child_ids(&task_prefix, &stored_tasks, &task_titles);
        let subtasks: Vec<PlanCard<'_>> = lot
            .tasks
            .iter()
            .zip(task_ids)
            .map(|(task, id)| PlanCard {
                id,
                parent: &stage.id,
                who: stage.who,
                title: task,
                description: None,
            })
            .collect();
        sync_plan_level(conn, project_id, item, author, &stage.id, &task_prefix, &subtasks)?;
    }
    Ok(())
}

pub(super) fn insert_plan_card(
    conn: &Connection,
    project_id: i64,
    item: &BacklogItem,
    author: &str,
    card: &PlanCard<'_>,
) -> Result<(), DbError> {
    let activity = vec![activity_entry(
        &card.id,
        1,
        ActivityTexts::of(conn)?.stage_from_plan(&item.id),
    )];
    conn.execute(
        INSERT_PLAN_CARD_SQL,
        params![
            project_id,
            card.id,
            card.title,
            item.kind,
            NEW_CARD_STATE,
            card.parent,
            true,
            DEFAULT_COLUMN,
            card.who,
            author,
            card.description,
            ORIGIN_AGENT,
            to_json(&card.id, "activity", &activity)?,
        ],
    )?;
    Ok(())
}

pub(in crate::db) fn refresh_children(conn: &Connection, project_id: i64, parent_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        REFRESH_CHILDREN_SQL,
        params![project_id, parent_id, DONE_COLUMN, IN_REVIEW_COLUMN],
    )?;
    Ok(())
}

pub(super) fn parent_of(conn: &Connection, project_id: i64, id: &str) -> Result<Option<String>, DbError> {
    Ok(conn
        .query_row(
            "SELECT parent FROM backlog_items WHERE project_id = ?1 AND id = ?2",
            params![project_id, id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}

pub(super) fn refresh_parent_of(conn: &Connection, project_id: i64, id: &str) -> Result<(), DbError> {
    if let Some(parent) = parent_of(conn, project_id, id)? {
        refresh_children(conn, project_id, &parent)?;
        sync_parent_column(conn, project_id, &parent)?;
    }
    Ok(())
}
