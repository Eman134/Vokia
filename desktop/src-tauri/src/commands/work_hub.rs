use serde::Serialize;
use tauri::State;

use crate::db::{Db, DbState};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalActiveThread {
    pub project_id: i64,
    pub project_name: String,
    pub project_color: Option<String>,
    pub project_symbol: String,
    pub item_id: String,
    pub public_id: Option<String>,
    pub title: String,
    pub column: String,
    pub status_group: String,
    pub active_agent: String,
    pub last_message_preview: String,
    pub last_activity_at: i64,
    pub message_count: i64,
}

#[tauri::command]
pub fn list_global_active_threads(
    db: State<'_, DbState>,
) -> Result<Vec<GlobalActiveThread>, String> {
    global_active_threads(db.require().map_err(|e| e.to_string())?)
}

pub(crate) fn global_active_threads(db: &Db) -> Result<Vec<GlobalActiveThread>, String> {
    let projects = db.list_projects().map_err(|e| e.to_string())?;
    let mut threads = Vec::new();

    for project in projects {
        let backlog = match db.list_backlog(project.id) {
            Ok(snap) => snap,
            Err(_) => continue,
        };
        let summaries = db
            .load_thread_summaries(project.id)
            .unwrap_or_default();

        for item in backlog.items {
            if item.parent.is_some() {
                continue;
            }
            let column = item.column.clone().unwrap_or_else(|| "Backlog".to_string());
            let summary = summaries.iter().find(|s| s.item_id == item.id);
            let message_count = summary.map(|s| s.message_count as i64).unwrap_or(0);
            let last_activity_at = summary.map(|s| s.last_activity as i64).unwrap_or(0);
            let last_preview = item.description.clone().unwrap_or_default();

            let status_group = match column.as_str() {
                "In progress" => "in-progress",
                "In review" => "in-review",
                "Ready" => "ready",
                "Done" if message_count > 0 => "done",
                _ if message_count > 0 => "recent",
                _ => continue,
            };

            let active_agent = summary
                .and_then(|s| s.participants.last().cloned())
                .unwrap_or_else(|| item.who.clone());

            threads.push(GlobalActiveThread {
                project_id: project.id,
                project_name: project.name.clone(),
                project_color: project.color.clone(),
                project_symbol: project.symbol.clone(),
                item_id: item.id,
                public_id: item.public_id,
                title: item.title,
                column,
                status_group: status_group.to_string(),
                active_agent,
                last_message_preview: last_preview.chars().take(140).collect(),
                last_activity_at,
                message_count,
            });
        }
    }

    threads.sort_by(|a, b| b.last_activity_at.cmp(&a.last_activity_at));
    Ok(threads)
}
