use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager};

use crate::db::{
    category_or_infer, DbState,
    LearningSuggestion, MemoryOriginType, NewProjectMemory, ProjectMemory, SkillScope,
    SuggestionStatus,
};
use crate::events::VokiaEvent;
use crate::orchestrator::memory_review::{
    apply_learning_suggestion_on_db, dismiss_learning_suggestion_on_db,
    run_memory_review_for_project, ReviewOutcome, ReviewTrigger,
};

use super::args::{ApplyLearningSuggestionArgs, DismissLearningSuggestionArgs, ForgetProjectMemoryArgs, ListLearningSuggestionsArgs, ListProjectMemoriesArgs, RunMemoryReviewArgs, SaveProjectMemoryArgs};

pub(super) fn now_millis_i64() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub(super) static MEMORY_ID_SEQ: AtomicU32 = AtomicU32::new(0);

// O sufixo sequencial evita colisão de chave quando dois fatos são salvos no mesmo milissegundo.
pub(super) fn next_memory_id(prefix: &str, now_ms: i64) -> String {
    let seq = MEMORY_ID_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{now_ms}-{seq}")
}

pub(crate) fn emit_learning_changed(app: &AppHandle, project_id: i64) {
    let db_state = app.state::<DbState>();
    let pending_count = db_state
        .db()
        .and_then(|db| db.count_pending_learning_suggestions(Some(project_id)).ok())
        .unwrap_or(0);
    let _ = crate::orchestrator::emit(
        app,
        VokiaEvent::LearningSuggestionsChanged {
            project_id,
            pending_count,
            new_count: 0,
        },
    );
}

pub(crate) async fn run_memory_review_exec(
    app: &AppHandle,
    args: RunMemoryReviewArgs,
) -> Result<ReviewOutcome, String> {
    let trigger = ReviewTrigger::parse(args.trigger.as_deref());
    run_memory_review_for_project(
        app,
        args.project_id,
        trigger,
        args.agent.as_deref(),
        args.card_id.as_deref(),
        None,
    )
    .await
}

pub(crate) fn list_learning_suggestions_exec(
    app: &AppHandle,
    args: ListLearningSuggestionsArgs,
) -> Result<Vec<LearningSuggestion>, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let status = args
        .status
        .as_deref()
        .and_then(SuggestionStatus::parse);
    db.list_learning_suggestions(args.project_id, status)
        .map_err(|e| e.to_string())
}

pub(crate) fn apply_learning_suggestion_exec(
    app: &AppHandle,
    args: ApplyLearningSuggestionArgs,
) -> Result<LearningSuggestion, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let locale = crate::i18n::locale_from_app(app);
    let existing = db
        .get_learning_suggestion(&args.id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| crate::i18n::format(locale, "memoryReview.suggestionNotFound", &[("id", &args.id)]))?;
    let project_path = db
        .project(existing.project_id)
        .ok()
        .map(|p| PathBuf::from(p.path));
    let app_data_dir = app.path().app_data_dir().ok();
    let scope_override = args.scope.as_deref().map(SkillScope::parse);
    let updated = apply_learning_suggestion_on_db(
        db,
        &args.id,
        scope_override,
        project_path.as_deref(),
        app_data_dir.as_deref(),
        now_millis_i64(),
    )?;
    emit_learning_changed(app, updated.project_id);
    Ok(updated)
}

pub(crate) fn dismiss_learning_suggestion_exec(
    app: &AppHandle,
    args: DismissLearningSuggestionArgs,
) -> Result<LearningSuggestion, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let updated = dismiss_learning_suggestion_on_db(db, &args.id, now_millis_i64())?;
    emit_learning_changed(app, updated.project_id);
    Ok(updated)
}

pub(crate) fn list_project_memories_exec(
    app: &AppHandle,
    args: ListProjectMemoriesArgs,
) -> Result<Vec<ProjectMemory>, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    db.list_project_memories(args.project_id)
        .map_err(|e| e.to_string())
}

pub(crate) fn forget_project_memory_exec(
    app: &AppHandle,
    args: ForgetProjectMemoryArgs,
) -> Result<bool, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let deleted = db
        .forget_project_memory(args.project_id, args.memory_id.trim())
        .map_err(|e| e.to_string())?;
    if deleted {
        emit_learning_changed(app, args.project_id);
    }
    Ok(deleted)
}

pub(crate) fn save_project_memory_exec(
    app: &AppHandle,
    args: SaveProjectMemoryArgs,
) -> Result<ProjectMemory, String> {
    let locale = crate::i18n::locale_from_app(app);
    let fact = args.fact.trim();
    if fact.is_empty() {
        return Err(crate::i18n::text(locale, "commandsExt.learning.rememberFactRequired").to_string());
    }
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let now_ms = now_millis_i64();
    let id = next_memory_id("mem-manual", now_ms);
    let source = args.source.as_deref().unwrap_or("comando /lembrar");
    let category = category_or_infer(args.category.as_deref(), source, fact);
    db.insert_project_memory(&NewProjectMemory {
        id: &id,
        project_id: args.project_id,
        fact,
        source,
        origin_type: MemoryOriginType::Manual,
        pinned: true,
        author: Some("você"),
        category: Some(category),
        now_ms,
    })
    .map_err(|e| e.to_string())?;
    emit_learning_changed(app, args.project_id);
    let (wing, room) = crate::db::learning::infer_wing_and_room(source, fact);
    Ok(ProjectMemory {
        id,
        project_id: args.project_id,
        fact: fact.to_string(),
        source: source.to_string(),
        origin_type: MemoryOriginType::Manual,
        pinned: true,
        author: Some("você".to_string()),
        valid_from: Some(now_ms),
        valid_until: None,
        superseded_by: None,
        wing: Some(wing),
        room: Some(room),
        category,
        usage: Default::default(),
        created_at: now_ms,
        updated_at: now_ms,
    })
}
