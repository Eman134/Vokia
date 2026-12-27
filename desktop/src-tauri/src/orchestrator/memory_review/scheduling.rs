use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::diagnostics::guard_task;
use crate::orchestrator::economy::EconomyLevel;
use crate::state::AppState;
use crate::db::{
    Db, DbState, LEARNING_MODE_ASK, LEARNING_MODE_OFF,
};

use super::guard::now_millis_i64;
use super::limits::{IDLE_MIN_NEW_TURNS, IDLE_REVIEW_SECS, IDLE_WATCHER_INTERVAL_SECS, MAX_WORK_STEPS};
use super::review_run::run_memory_review_for_project;
use super::trigger::{PreCapturedSnapshot, ReviewTrigger};

pub fn capture_review_snapshot(db: &Db, project_id: i64) -> PreCapturedSnapshot {
    let review_state = db.get_learning_review_state(project_id).unwrap_or_default();
    let messages = db
        .list_messages_for_review(project_id, review_state.last_reviewed_message_id, 120)
        .unwrap_or_default();
    let last_message_id = messages.last().map_or(review_state.last_reviewed_message_id, |m| m.id);
    let steps = db
        .list_work_steps_for_review(project_id, review_state.last_reviewed_step_id, MAX_WORK_STEPS)
        .unwrap_or_default();
    let last_step_id = steps.iter().map(|step| step.id).max().unwrap_or(review_state.last_reviewed_step_id);
    let work_steps = steps.into_iter().map(|step| step.block).collect();
    PreCapturedSnapshot {
        messages,
        work_steps,
        last_message_id,
        last_step_id,
    }
}

pub fn schedule_memory_review(
    app: &AppHandle,
    project_id: i64,
    trigger: ReviewTrigger,
    agent: Option<String>,
    card_id: Option<String>,
    snapshot: Option<PreCapturedSnapshot>,
) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = run_memory_review_for_project(
            &app,
            project_id,
            trigger,
            agent.as_deref(),
            card_id.as_deref(),
            snapshot,
        )
        .await;
    });
}

pub fn on_turn_completed_for_learning(
    app: &AppHandle,
    project_id: i64,
    agent: &Agent,
    item_id: Option<&str>,
) {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    let mode = db.learning_mode().unwrap_or_else(|_| LEARNING_MODE_ASK.to_string());
    if mode == LEARNING_MODE_OFF {
        return;
    }
    let cadence = db.learning_turn_cadence().unwrap_or(20);
    let now_ms = now_millis_i64();
    let Ok(state) = db.record_turn_completed_for_learning(project_id, now_ms) else {
        return;
    };
    if cadence > 0 && state.turns_since_review >= cadence {
        schedule_memory_review(
            app,
            project_id,
            ReviewTrigger::TurnCadence,
            Some(agent.as_str().to_string()),
            item_id.map(str::to_string),
            None,
        );
    }
}

pub fn spawn_memory_review_idle_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(IDLE_WATCHER_INTERVAL_SECS)).await;
            let watcher = app.clone();
            guard_task("memory_review", async move { review_idle_projects(&watcher).await }).await;
        }
    });
}

async fn review_idle_projects(app: &AppHandle) {
    if matches!(app.state::<AppState>().economy.level(), EconomyLevel::Economic) {
        return;
    }
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    if db.learning_mode().is_ok_and(|mode| mode == LEARNING_MODE_OFF) {
        return;
    }
    let cutoff = now_millis_i64().saturating_sub((IDLE_REVIEW_SECS * 1000) as i64);
    for project_id in db.list_idle_learning_candidates(cutoff, IDLE_MIN_NEW_TURNS).unwrap_or_default() {
        let _ = run_memory_review_for_project(app, project_id, ReviewTrigger::Idle, None, None, None).await;
    }
}
