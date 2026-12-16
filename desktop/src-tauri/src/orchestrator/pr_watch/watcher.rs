use std::time::Duration;

use tauri::{AppHandle, Manager};

use super::check_pr::check_card_pr;
use super::linked::find_linked_pr_ref;
use crate::db::DbState;

const PR_POLL_INTERVAL: Duration = Duration::from_secs(60);
const DONE_COLUMN: &str = "Done";

fn poll_open_prs(app: &AppHandle) {
    let db_state = app.state::<DbState>();
    let Ok(db) = db_state.require() else { return };
    let Ok(projects) = db.list_projects() else {
        return;
    };
    for project in projects {
        let Ok(snapshot) = db.list_backlog(project.id) else {
            continue;
        };
        for item in snapshot.items {
            if item.column.as_deref() != Some(DONE_COLUMN)
                && find_linked_pr_ref(&item.links).is_some()
            {
                let _ = check_card_pr(app, project.id, &item.id);
            }
        }
    }
}

pub fn spawn_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(PR_POLL_INTERVAL);
        loop {
            interval.tick().await;
            let poller = app.clone();
            let _ = tokio::task::spawn_blocking(move || poll_open_prs(&poller)).await;
        }
    });
}
