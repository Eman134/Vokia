use tauri::AppHandle;

use crate::db::{
    LearningSuggestion, ProjectMemory,
};
use crate::orchestrator::memory_review::ReviewOutcome;

mod args;
mod graph_model;
mod memories;
mod file_touches;
mod context_graph;
mod graph_nodes;
mod graph_optimizations;
mod graph_query;
mod graph_save;
mod graph_prepopulate;
mod compact_context;

pub use args::{RunMemoryReviewArgs, ListLearningSuggestionsArgs, ApplyLearningSuggestionArgs, DismissLearningSuggestionArgs, ListProjectMemoriesArgs, GetContextGraphArgs, MemoryRelationInput, MemoryGraphQueryArgs, MemoryGraphSaveArgs, ForgetProjectMemoryArgs, SaveProjectMemoryArgs};
pub use graph_model::{QueryIntent, MemoryGraphQueryResult, ContextGraphNode, ContextGraphEdge, ContextGraph};
pub(crate) use memories::{emit_learning_changed, run_memory_review_exec, list_learning_suggestions_exec, apply_learning_suggestion_exec, dismiss_learning_suggestion_exec, list_project_memories_exec, forget_project_memory_exec, save_project_memory_exec};
pub(crate) use file_touches::normalize_graph_path_for_project;
pub(crate) use context_graph::get_context_graph_exec;
pub(crate) use graph_query::{stale_evidence_note, memory_graph_query_exec};
pub(crate) use graph_save::{copied_source_refusal, save_memory_graph_fact, memory_graph_save_exec};
pub(crate) use graph_prepopulate::{prepopulate_triage_graph_from_work_steps, prepopulate_card_graph_from_plan};
pub(crate) use compact_context::build_compact_memory_context_for_query;
#[cfg(test)]
pub(crate) use compact_context::build_compact_memory_context;

#[tauri::command]
pub async fn run_memory_review(
    app: AppHandle,
    args: RunMemoryReviewArgs,
) -> Result<ReviewOutcome, String> {
    run_memory_review_exec(&app, args).await
}

#[tauri::command]
pub fn list_learning_suggestions(
    app: AppHandle,
    args: Option<ListLearningSuggestionsArgs>,
) -> Result<Vec<LearningSuggestion>, String> {
    list_learning_suggestions_exec(&app, args.unwrap_or_default())
}

#[tauri::command]
pub fn apply_learning_suggestion(
    app: AppHandle,
    args: ApplyLearningSuggestionArgs,
) -> Result<LearningSuggestion, String> {
    apply_learning_suggestion_exec(&app, args)
}

#[tauri::command]
pub fn dismiss_learning_suggestion(
    app: AppHandle,
    args: DismissLearningSuggestionArgs,
) -> Result<LearningSuggestion, String> {
    dismiss_learning_suggestion_exec(&app, args)
}

#[tauri::command]
pub fn list_project_memories(
    app: AppHandle,
    args: ListProjectMemoriesArgs,
) -> Result<Vec<ProjectMemory>, String> {
    list_project_memories_exec(&app, args)
}

#[tauri::command]
pub fn save_project_memory(
    app: AppHandle,
    args: SaveProjectMemoryArgs,
) -> Result<ProjectMemory, String> {
    save_project_memory_exec(&app, args)
}

#[tauri::command]
pub fn forget_project_memory(
    app: AppHandle,
    args: ForgetProjectMemoryArgs,
) -> Result<bool, String> {
    forget_project_memory_exec(&app, args)
}

#[tauri::command]
pub fn get_context_graph(
    app: AppHandle,
    args: GetContextGraphArgs,
) -> Result<ContextGraph, String> {
    get_context_graph_exec(&app, args)
}

#[tauri::command]
pub fn memory_graph_query(
    app: AppHandle,
    args: MemoryGraphQueryArgs,
) -> Result<MemoryGraphQueryResult, String> {
    memory_graph_query_exec(&app, args)
}

#[tauri::command]
pub fn memory_graph_save(
    app: AppHandle,
    args: MemoryGraphSaveArgs,
) -> Result<ProjectMemory, String> {
    let saved = memory_graph_save_exec(&app, args)?;
    emit_learning_changed(&app, saved.project_id);
    Ok(saved)
}

#[tauri::command]
pub async fn scan_project_graph(
    app: AppHandle,
    project_id: i64,
    max_files: Option<usize>,
    max_entries: Option<usize>,
) -> Result<crate::orchestrator::repo_scan::ScanProjectGraphOutcome, String> {
    crate::orchestrator::repo_scan::scan_project_graph_for_project(&app, project_id, max_files, max_entries).await
}

#[cfg(test)]
mod tests;

