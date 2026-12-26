use rusqlite::{params, Connection, OptionalExtension};

use super::constants::IN_PROGRESS_COLUMN;
use super::plan_cards::{parent_of, refresh_children};
use super::rows::ensure_project;
use super::super::artifact_document_insert::{insert_document, DocumentInsert};
use super::super::artifacts::{artifact_id, delete_artifact};
use super::super::connection::Db;
use super::super::error::DbError;

const KEPT_PLAN_KIND: &str = "documento";

const DELETE_DESCENDANTS_SQL: &str = "WITH RECURSIVE descendants(id) AS ( \
    SELECT id FROM backlog_items WHERE project_id = ?1 AND (parent = ?2 OR id LIKE ?3) \
    UNION \
    SELECT child.id FROM backlog_items child JOIN descendants ON child.parent = descendants.id \
    WHERE child.project_id = ?1 \
) DELETE FROM backlog_items WHERE project_id = ?1 AND id IN (SELECT id FROM descendants)";

impl Db {
    pub fn delete_backlog_item(&self, project_id: i64, item_id: &str) -> Result<(), DbError> {
        self.delete_backlog_item_with_cascade(project_id, item_id, false)
    }

    // Sem cascata só o card sai: as etapas viram cards soltos e o texto do plano vira documento.
    pub fn delete_backlog_item_with_cascade(
        &self,
        project_id: i64,
        item_id: &str,
        cascade: bool,
    ) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let (column, title): (String, String) = tx
            .query_row(
                "SELECT \"column\", title FROM backlog_items WHERE project_id = ?1 AND id = ?2",
                params![project_id, item_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| DbError::BacklogItemNotFound(item_id.to_string()))?;
        if column == IN_PROGRESS_COLUMN {
            return Err(DbError::BacklogDeleteInProgress);
        }
        if cascade {
            let stage_ids = format!("{}.%", artifact_id(item_id));
            tx.execute(DELETE_DESCENDANTS_SQL, params![project_id, item_id, stage_ids])?;
        } else {
            keep_plan_document(&tx, project_id, item_id, &title)?;
            tx.execute(
                "UPDATE backlog_items SET parent = NULL WHERE project_id = ?1 AND parent = ?2",
                params![project_id, item_id],
            )?;
        }
        tx.execute(
            "DELETE FROM item_plans WHERE project_id = ?1 AND item_id = ?2",
            params![project_id, item_id],
        )?;
        delete_artifact(&tx, project_id, item_id)?;
        let parent = parent_of(&tx, project_id, item_id)?;
        tx.execute(
            "DELETE FROM backlog_items WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id],
        )?;
        if let Some(parent) = parent {
            refresh_children(&tx, project_id, &parent)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_plan_cascade(&self, project_id: i64, plan_id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let item_id: String = tx
            .query_row(
                "SELECT item_id FROM artifacts WHERE project_id = ?1 AND id = ?2",
                params![project_id, plan_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| DbError::ArtifactNotFound(plan_id.to_string()))?;
        tx.execute(
            "DELETE FROM backlog_items WHERE project_id = ?1 AND id LIKE ?2",
            params![project_id, format!("{plan_id}.%")],
        )?;
        tx.execute(
            "DELETE FROM item_plans WHERE project_id = ?1 AND (plan_id = ?2 OR item_id = ?3)",
            params![project_id, plan_id, item_id],
        )?;
        delete_artifact(&tx, project_id, &item_id)?;
        tx.execute(
            "UPDATE backlog_items SET plan = NULL, plan_note = NULL WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id],
        )?;
        refresh_children(&tx, project_id, &item_id)?;
        tx.commit()?;
        Ok(())
    }
}

fn keep_plan_document(conn: &Connection, project_id: i64, item_id: &str, item_title: &str) -> Result<(), DbError> {
    let artifact = conn
        .query_row(
            "SELECT title, summary, detail, author FROM artifacts WHERE project_id = ?1 AND item_id = ?2",
            params![project_id, item_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let plan: Option<(String, String, String, Option<String>)> = match artifact {
        Some(found) => Some(found),
        None => conn
            .query_row(
                "SELECT text FROM item_plans WHERE project_id = ?1 AND item_id = ?2 AND trim(text) <> ''",
                params![project_id, item_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .map(|text| (item_title.to_string(), String::new(), text, None)),
    };
    let Some((title, summary, body, author)) = plan else {
        return Ok(());
    };
    insert_document(
        conn,
        project_id,
        &DocumentInsert {
            kind: KEPT_PLAN_KIND,
            title: &title,
            summary: &summary,
            body: &body,
            author: author.as_deref(),
            ..DocumentInsert::default()
        },
    )?;
    Ok(())
}
