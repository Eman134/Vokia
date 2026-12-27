use rusqlite::{params, OptionalExtension};

use super::category::MemoryCategory;
use super::model::{LearningSuggestion, NewLearningSuggestion, SkillScope, SuggestionKind, SuggestionOperation, SuggestionStatus};
use super::super::connection::Db;
use super::super::error::DbError;

pub(super) fn decode_suggestion_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<LearningSuggestion> {
    let kind_raw: String = row.get(2)?;
    let op_raw: String = row.get(3)?;
    let status_raw: String = row.get(4)?;
    let scope_raw: String = row.get(7)?;
    Ok(LearningSuggestion {
        id: row.get(0)?,
        project_id: row.get(1)?,
        kind: SuggestionKind::parse(&kind_raw).unwrap_or(SuggestionKind::Memory),
        operation: SuggestionOperation::parse(&op_raw).unwrap_or(SuggestionOperation::Add),
        status: SuggestionStatus::parse(&status_raw).unwrap_or(SuggestionStatus::Pending),
        target_memory_id: row.get(5)?,
        skill_slug: row.get(6)?,
        skill_scope: SkillScope::parse(&scope_raw),
        title: row.get(8)?,
        content: row.get(9)?,
        previous_content: row.get(10)?,
        rationale: row.get(11)?,
        source_agent: row.get(12)?,
        source_card_id: row.get(13)?,
        provider_id: row.get(14)?,
        model: row.get(15)?,
        created_at: row.get(16)?,
        updated_at: row.get(17)?,
        resolved_at: row.get(18)?,
        category: row.get::<_, Option<String>>(19)?.as_deref().and_then(MemoryCategory::parse),
    })
}
impl Db {

    pub fn insert_learning_suggestion(
        &self,
        suggestion: &NewLearningSuggestion<'_>,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        let inserted = conn.execute(
            "INSERT INTO learning_suggestions \
                (id, project_id, kind, operation, status, target_memory_id, skill_slug, skill_scope, \
                 title, content, previous_content, rationale, source_agent, source_card_id, \
                 provider_id, model, created_at, updated_at, resolved_at, category) \
             SELECT ?1, id, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?17, ?18, ?19 \
             FROM projects WHERE id = ?2",
            params![
                suggestion.id,
                suggestion.project_id,
                suggestion.kind.as_str(),
                suggestion.operation.as_str(),
                suggestion.status.as_str(),
                suggestion.target_memory_id,
                suggestion.skill_slug,
                suggestion.skill_scope.as_str(),
                suggestion.title,
                suggestion.content,
                suggestion.previous_content,
                suggestion.rationale,
                suggestion.source_agent,
                suggestion.source_card_id,
                suggestion.provider_id,
                suggestion.model,
                suggestion.now_ms,
                if suggestion.status == SuggestionStatus::Pending {
                    None::<i64>
                } else {
                    Some(suggestion.now_ms)
                },
                suggestion.category.map(MemoryCategory::as_str),
            ],
        )?;
        if inserted == 0 {
            return Err(DbError::ProjectNotFound(suggestion.project_id));
        }
        Ok(())
    }

    pub fn list_learning_suggestions(
        &self,
        project_id: Option<i64>,
        status: Option<SuggestionStatus>,
    ) -> Result<Vec<LearningSuggestion>, DbError> {
        let conn = self.read_conn()?;
        let status_str = status.map(SuggestionStatus::as_str);
        let mut stmt = conn.prepare_cached(
            "SELECT id, project_id, kind, operation, status, target_memory_id, skill_slug, skill_scope, \
                    title, content, previous_content, rationale, source_agent, source_card_id, \
                    provider_id, model, created_at, updated_at, resolved_at, category \
             FROM learning_suggestions \
             WHERE (?1 IS NULL OR project_id = ?1) \
               AND (?2 IS NULL OR status = ?2) \
             ORDER BY created_at DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![project_id, status_str], decode_suggestion_row)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub fn get_learning_suggestion(&self, id: &str) -> Result<Option<LearningSuggestion>, DbError> {
        let conn = self.read_conn()?;
        conn.query_row(
            "SELECT id, project_id, kind, operation, status, target_memory_id, skill_slug, skill_scope, \
                    title, content, previous_content, rationale, source_agent, source_card_id, \
                    provider_id, model, created_at, updated_at, resolved_at, category \
             FROM learning_suggestions \
             WHERE id = ?1",
            [id],
            decode_suggestion_row,
        )
        .optional()
        .map_err(DbError::from)
    }

    pub fn resolve_learning_suggestion(
        &self,
        id: &str,
        status: SuggestionStatus,
        resolved_at: i64,
    ) -> Result<bool, DbError> {
        let conn = self.conn()?;
        let updated = conn.execute(
            "UPDATE learning_suggestions \
             SET status = ?2, updated_at = ?3, resolved_at = ?3 \
             WHERE id = ?1 AND status = 'pending'",
            params![id, status.as_str(), resolved_at],
        )?;
        Ok(updated > 0)
    }

    pub fn count_pending_learning_suggestions(
        &self,
        project_id: Option<i64>,
    ) -> Result<usize, DbError> {
        let conn = self.read_conn()?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM learning_suggestions \
             WHERE status = 'pending' AND (?1 IS NULL OR project_id = ?1)",
            [project_id],
            |row| row.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or(0))
    }
}
