use tauri::{AppHandle, Manager};

use crate::db::{Db, DbState, NewCard};
use crate::state::PendingDecision;

use super::super::emit::emit_backlog_changed;
use super::super::error::FlowError;

const QUICK_RUN_PREFIX: &str = "quick-";
const FAST_PATH_ORIGIN: &str = "fast_path";
const PROMOTED_TITLE_FALLBACK: &str = "Fast Path promovido";
const PROMOTION_KEYWORDS: [&str; 2] = ["promover", "card"];

pub(super) fn wants_promotion(answer: &str) -> bool {
    let lower = answer.to_lowercase();
    PROMOTION_KEYWORDS.iter().any(|keyword| lower.contains(keyword))
}

// Card já existente segue como está; um quick run vira card novo e leva junto o worktree e a branch dele.
pub(super) fn promote_fast_path(app: &AppHandle, decision: &PendingDecision) -> Result<String, FlowError> {
    let db_state = app.state::<DbState>();
    let db = db_state.require()?;
    match decision.item_id.as_deref() {
        Some(existing) if !existing.starts_with(QUICK_RUN_PREFIX) => Ok(existing.to_string()),
        quick_id => {
            let created = db.create_card(decision.project_id, &promoted_card(decision))?;
            if let Some(quick_id) = quick_id {
                carry_quick_run(db, decision.project_id, quick_id, &created.id);
            }
            let _ = emit_backlog_changed(app, decision.project_id);
            Ok(created.id)
        }
    }
}

fn promoted_card(decision: &PendingDecision) -> NewCard {
    let title = if decision.title.trim().is_empty() {
        PROMOTED_TITLE_FALLBACK.to_string()
    } else {
        decision.title.clone()
    };
    let description = [&decision.detail, &decision.request]
        .into_iter()
        .find(|text| !text.trim().is_empty())
        .cloned();
    NewCard {
        title,
        description,
        origin: FAST_PATH_ORIGIN.to_string(),
        links: Vec::new(),
    }
}

fn carry_quick_run(db: &Db, project_id: i64, quick_id: &str, card_id: &str) {
    let Ok(Some(quick_run)) = db.get_quick_run(project_id, quick_id) else {
        return;
    };
    if let (Some(worktree), Some(branch)) = (quick_run.worktree_path, quick_run.branch) {
        let _ = db.set_item_worktree(project_id, card_id, Some(&worktree), Some(&branch));
    }
    let _ = db.mark_quick_run_promoted(project_id, quick_id, card_id);
}
