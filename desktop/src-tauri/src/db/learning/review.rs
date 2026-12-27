use rusqlite::{params, OptionalExtension};

use super::model::{LearningReviewState, ReviewMessageEntry};
use super::super::connection::Db;
use super::super::error::DbError;

impl Db {

    pub fn get_learning_review_state(
        &self,
        project_id: i64,
    ) -> Result<LearningReviewState, DbError> {
        let conn = self.read_conn()?;
        let row = conn
            .query_row(
                "SELECT project_id, last_reviewed_message_id, turns_since_review, last_turn_at, last_review_at, \
                        last_reviewed_step_id, failed_attempts, retry_after \
                 FROM learning_review_state WHERE project_id = ?1",
                [project_id],
                |row| {
                    let turns: i64 = row.get(2)?;
                    Ok(LearningReviewState {
                        project_id: row.get(0)?,
                        last_reviewed_message_id: row.get(1)?,
                        turns_since_review: u32::try_from(turns).unwrap_or(0),
                        last_turn_at: row.get(3)?,
                        last_review_at: row.get(4)?,
                        last_reviewed_step_id: row.get(5)?,
                        failed_attempts: row.get(6)?,
                        retry_after: row.get(7)?,
                    })
                },
            )
            .optional()?;
        Ok(row.unwrap_or(LearningReviewState {
            project_id,
            ..Default::default()
        }))
    }

    pub fn record_turn_completed_for_learning(
        &self,
        project_id: i64,
        now_ms: i64,
    ) -> Result<LearningReviewState, DbError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO learning_review_state (project_id, last_reviewed_message_id, turns_since_review, last_turn_at, last_review_at) \
             SELECT id, 0, 1, ?2, 0 FROM projects WHERE id = ?1 \
             ON CONFLICT(project_id) DO UPDATE SET \
                turns_since_review = learning_review_state.turns_since_review + 1, \
                last_turn_at = excluded.last_turn_at",
            params![project_id, now_ms],
        )?;
        drop(conn);
        self.get_learning_review_state(project_id)
    }

    pub fn mark_learning_review_completed(
        &self,
        project_id: i64,
        last_message_id: i64,
        last_step_id: i64,
        now_ms: i64,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO learning_review_state (project_id, last_reviewed_message_id, turns_since_review, last_turn_at, last_review_at, last_reviewed_step_id) \
             SELECT id, ?2, 0, ?3, ?3, ?4 FROM projects WHERE id = ?1 \
             ON CONFLICT(project_id) DO UPDATE SET \
                last_reviewed_message_id = MAX(learning_review_state.last_reviewed_message_id, excluded.last_reviewed_message_id), \
                last_reviewed_step_id = MAX(learning_review_state.last_reviewed_step_id, excluded.last_reviewed_step_id), \
                turns_since_review = 0, \
                failed_attempts = 0, \
                retry_after = 0, \
                last_review_at = excluded.last_review_at",
            params![project_id, last_message_id, now_ms, last_step_id],
        )?;
        Ok(())
    }

    pub fn mark_learning_review_failed(&self, project_id: i64, retry_after: i64) -> Result<(), DbError> {
        self.conn()?.execute(
            "INSERT INTO learning_review_state (project_id, last_reviewed_message_id, turns_since_review, last_turn_at, last_review_at, failed_attempts, retry_after) \
             SELECT id, 0, 0, 0, 0, 1, ?2 FROM projects WHERE id = ?1 \
             ON CONFLICT(project_id) DO UPDATE SET \
                failed_attempts = learning_review_state.failed_attempts + 1, \
                retry_after = excluded.retry_after",
            params![project_id, retry_after],
        )?;
        Ok(())
    }

    pub fn list_idle_learning_candidates(
        &self,
        idle_before_ms: i64,
        min_turns: u32,
    ) -> Result<Vec<i64>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT project_id FROM learning_review_state \
             WHERE turns_since_review >= ?1 \
               AND last_turn_at > 0 \
               AND last_turn_at <= ?2",
        )?;
        let rows = stmt.query_map(params![min_turns as i64, idle_before_ms], |row| row.get(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub fn list_messages_for_review(
        &self,
        project_id: i64,
        after_id: i64,
        limit: usize,
    ) -> Result<Vec<ReviewMessageEntry>, DbError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT id, from_agent, to_agent, text, item_id FROM ( \
                 SELECT id, from_agent, to_agent, text, item_id \
                 FROM messages \
                 WHERE project_id = ?1 AND id > ?2 AND trim(text) <> '' \
                 ORDER BY id DESC LIMIT ?3 \
             ) ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![project_id, after_id, limit as i64], |row| {
            Ok(ReviewMessageEntry {
                id: row.get(0)?,
                from_agent: row.get(1)?,
                to_agent: row.get(2)?,
                text: row.get(3)?,
                item_id: row.get(4)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub fn list_item_messages(
        &self,
        project_id: i64,
        item_id: &str,
        limit: usize,
    ) -> Result<Vec<ReviewMessageEntry>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT id, from_agent, to_agent, text, item_id FROM ( \
                 SELECT id, from_agent, to_agent, text, item_id \
                 FROM messages \
                 WHERE project_id = ?1 AND item_id = ?2 AND trim(text) <> '' \
                 ORDER BY id DESC LIMIT ?3 \
             ) ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![project_id, item_id, limit as i64], |row| {
            Ok(ReviewMessageEntry {
                id: row.get(0)?,
                from_agent: row.get(1)?,
                to_agent: row.get(2)?,
                text: row.get(3)?,
                item_id: row.get(4)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub fn list_work_steps_for_review(
        &self,
        project_id: i64,
        after_id: i64,
        limit: usize,
    ) -> Result<Vec<super::super::work_steps::TurnWorkStepsRecord>, DbError> {
        let (mut records, _) = self.list_history_work_steps(project_id, None, None, limit, 0)?;
        records.retain(|record| record.id > after_id);
        Ok(records)
    }
}
