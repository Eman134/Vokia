use std::path::Path;

use crate::commands::learning::copied_source_refusal;
use crate::db::{
    Db, LearningSuggestion, MemoryOriginType, NewProjectMemory, SkillScope, SuggestionKind, SuggestionOperation,
    SuggestionStatus,
};
use crate::i18n::{self, Locale};

use super::guard::next_id;
use super::skills::{ensure_valid_skill_markdown, skill_file_path, write_skill_file};

const REVIEW_SOURCE: &str = "review";

pub fn apply_learning_suggestion_on_db(
    db: &Db,
    suggestion_id: &str,
    scope_override: Option<SkillScope>,
    project_path: Option<&Path>,
    app_data_dir: Option<&Path>,
    now_ms: i64,
) -> Result<LearningSuggestion, String> {
    let locale = i18n::locale_from_db(db);
    let suggestion = load_suggestion(db, locale, suggestion_id)?;
    if suggestion.status != SuggestionStatus::Pending {
        return Err(i18n::format(
            locale,
            "memoryReview.suggestionNotPendingWithStatus",
            &[("id", suggestion_id), ("status", suggestion.status.as_str())],
        ));
    }
    match suggestion.kind {
        SuggestionKind::Memory => apply_memory_suggestion(db, locale, &suggestion, now_ms)?,
        SuggestionKind::Skill => {
            let scope = scope_override.unwrap_or(suggestion.skill_scope);
            apply_skill_suggestion(locale, &suggestion, scope, project_path, app_data_dir)?
        }
    }
    db.resolve_learning_suggestion(suggestion_id, SuggestionStatus::Applied, now_ms)
        .map_err(|e| e.to_string())?;
    db.get_learning_suggestion(suggestion_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| i18n::format(locale, "memoryReview.suggestionNotFoundAfterApply", &[("id", suggestion_id)]))
}

fn load_suggestion(db: &Db, locale: Locale, suggestion_id: &str) -> Result<LearningSuggestion, String> {
    db.get_learning_suggestion(suggestion_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| i18n::format(locale, "memoryReview.suggestionNotFound", &[("id", suggestion_id)]))
}

fn apply_memory_suggestion(db: &Db, locale: Locale, suggestion: &LearningSuggestion, now_ms: i64) -> Result<(), String> {
    let source = suggestion.source_card_id.as_deref().unwrap_or(REVIEW_SOURCE);
    if matches!(suggestion.operation, SuggestionOperation::Add | SuggestionOperation::Update) {
        if let Some(refusal) = copied_source_refusal(db, suggestion.project_id, &suggestion.content, suggestion.source_card_id.as_deref()) {
            return Err(refusal);
        }
    }
    let changed = match suggestion.operation {
        SuggestionOperation::Add | SuggestionOperation::Create => {
            db.insert_project_memory(&NewProjectMemory {
                id: &next_id("mem", now_ms),
                project_id: suggestion.project_id,
                fact: &suggestion.content,
                source,
                origin_type: MemoryOriginType::Review,
                pinned: false,
                author: suggestion.source_agent.as_deref(),
                category: suggestion.category,
                now_ms,
            })
            .map_err(|e| e.to_string())?;
            true
        }
        SuggestionOperation::Update => {
            let target_id = suggestion
                .target_memory_id
                .as_deref()
                .ok_or_else(|| i18n::text(locale, "memoryReview.updateMissingMemoryId").to_string())?;
            db.update_project_memory_guarded(suggestion.project_id, target_id, &suggestion.content, source, now_ms)
                .map_err(|e| e.to_string())?
        }
        SuggestionOperation::Forget => {
            let target_id = suggestion
                .target_memory_id
                .as_deref()
                .ok_or_else(|| i18n::text(locale, "memoryReview.forgetMissingMemoryId").to_string())?;
            db.delete_project_memory_guarded(suggestion.project_id, target_id)
                .map_err(|e| e.to_string())?
        }
    };
    if changed {
        Ok(())
    } else {
        Err(i18n::text(locale, "memoryReview.memoryProtectedOrMissing").to_string())
    }
}

fn apply_skill_suggestion(
    locale: Locale,
    suggestion: &LearningSuggestion,
    scope: SkillScope,
    project_path: Option<&Path>,
    app_data_dir: Option<&Path>,
) -> Result<(), String> {
    let slug = suggestion
        .skill_slug
        .as_deref()
        .ok_or_else(|| i18n::text(locale, "memoryReview.skillMissingSlug").to_string())?;
    let valid_md = ensure_valid_skill_markdown(locale, slug, Some(&suggestion.title), None, &suggestion.content)?;
    let path = skill_file_path(locale, slug, scope, project_path, app_data_dir)?;
    write_skill_file(&path, &valid_md)
}

pub fn dismiss_learning_suggestion_on_db(
    db: &Db,
    suggestion_id: &str,
    now_ms: i64,
) -> Result<LearningSuggestion, String> {
    let locale = i18n::locale_from_db(db);
    let suggestion = load_suggestion(db, locale, suggestion_id)?;
    if suggestion.status != SuggestionStatus::Pending {
        return Err(i18n::format(locale, "memoryReview.suggestionNotPending", &[("id", suggestion_id)]));
    }
    db.resolve_learning_suggestion(suggestion_id, SuggestionStatus::Dismissed, now_ms)
        .map_err(|e| e.to_string())?;
    db.get_learning_suggestion(suggestion_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| i18n::format(locale, "memoryReview.suggestionNotFoundAfterDismiss", &[("id", suggestion_id)]))
}
