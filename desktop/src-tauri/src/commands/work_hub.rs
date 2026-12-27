use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{parse_activity_timestamp_ms, Db, DbState, RecentChannel};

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

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListGlobalActiveThreadsArgs {
    #[serde(default)]
    pub project_id: Option<i64>,
}

pub(crate) fn list_global_active_threads_exec(
    app: &AppHandle,
    args: ListGlobalActiveThreadsArgs,
) -> Result<Vec<GlobalActiveThread>, String> {
    let state = app.state::<DbState>();
    global_active_threads(state.require().map_err(|e| e.to_string())?, args.project_id)
}

#[tauri::command]
pub async fn list_global_active_threads(app: AppHandle) -> Result<Vec<GlobalActiveThread>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        list_global_active_threads_exec(&app, ListGlobalActiveThreadsArgs::default())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetThreadPinnedArgs {
    pub key: String,
    pub pinned: bool,
}

pub(crate) fn list_pinned_threads_exec(app: &AppHandle) -> Result<Vec<String>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    db.list_pinned_threads().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_pinned_threads(app: AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || list_pinned_threads_exec(&app))
        .await
        .map_err(|e| e.to_string())?
}

pub(crate) fn set_thread_pinned_exec(
    app: &AppHandle,
    args: SetThreadPinnedArgs,
) -> Result<Vec<String>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    db.set_thread_pinned(&args.key, args.pinned)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_thread_pinned(
    app: AppHandle,
    key: String,
    pinned: bool,
) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        set_thread_pinned_exec(&app, SetThreadPinnedArgs { key, pinned })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_recent_channels(app: AppHandle) -> Result<Vec<RecentChannel>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|e| e.to_string())?;
        db.list_recent_channels().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

// Card que ainda não tem conversa: vale o último registro da atividade dele, como a criação.
fn last_card_activity(activity: Option<&str>) -> i64 {
    #[derive(Deserialize)]
    struct Entry {
        at: String,
    }
    activity
        .and_then(|raw| serde_json::from_str::<Vec<Entry>>(raw).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| parse_activity_timestamp_ms(&entry.at))
        .max()
        .unwrap_or(0)
}

pub(crate) fn global_active_threads(
    db: &Db,
    project_id: Option<i64>,
) -> Result<Vec<GlobalActiveThread>, String> {
    let conn = db.read_conn().map_err(|e| e.to_string())?;
    let user = crate::events::Speaker::User.as_str();
    let mut stmt = conn
        .prepare(
            "WITH msg_stats AS ( \
                 SELECT project_id, item_id, \
                        COUNT(*) AS message_count, \
                        MAX(created_at) AS last_activity, \
                        MAX(CASE WHEN from_agent <> ?2 THEN id END) AS last_agent_msg_id \
                 FROM messages \
                 WHERE item_id IS NOT NULL AND item_id <> '' \
                   AND (?1 IS NULL OR project_id = ?1) \
                 GROUP BY project_id, item_id \
             ) \
             SELECT p.id, p.name, p.color, p.symbol, \
                    b.id, b.public_id, b.title, COALESCE(NULLIF(b.\"column\", ''), 'Backlog'), \
                    COALESCE(b.description, ''), b.who, \
                    COALESCE(m.message_count, 0), \
                    COALESCE(m.last_activity, b.closed_at, b.cycle_started_at), \
                    lm.from_agent, b.activity \
             FROM backlog_items b \
             JOIN projects p ON p.id = b.project_id \
             LEFT JOIN msg_stats m ON m.project_id = b.project_id AND m.item_id = b.id \
             LEFT JOIN messages lm ON lm.id = m.last_agent_msg_id \
             WHERE b.parent IS NULL \
               AND (?1 IS NULL OR b.project_id = ?1) \
               AND (COALESCE(NULLIF(b.\"column\", ''), 'Backlog') IN ('In progress', 'In review', 'Ready') \
                    OR (b.\"column\" = 'Done' AND b.archived_at IS NULL) \
                    OR COALESCE(m.message_count, 0) > 0)",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(rusqlite::params![project_id, user], |row| {
            let column: String = row.get(7)?;
            let message_count: i64 = row.get(10)?;
            let status_group = match column.as_str() {
                "In progress" => "in-progress",
                "In review" => "in-review",
                "Ready" => "ready",
                "Done" => "done",
                _ => "backlog",
            };
            let description: String = row.get(8)?;
            let who: String = row.get(9)?;
            let last_agent: Option<String> = row.get(12)?;
            Ok(GlobalActiveThread {
                project_id: row.get(0)?,
                project_name: row.get(1)?,
                project_color: row.get(2)?,
                project_symbol: row.get(3)?,
                item_id: row.get(4)?,
                public_id: row.get(5)?,
                title: row.get(6)?,
                column,
                status_group: status_group.to_string(),
                active_agent: last_agent.unwrap_or(who),
                last_message_preview: description.chars().take(140).collect(),
                last_activity_at: match row.get::<_, Option<i64>>(11)? {
                    Some(at) => at,
                    None => last_card_activity(row.get::<_, Option<String>>(13)?.as_deref()),
                },
                message_count,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut threads = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    threads.sort_by_key(|thread| std::cmp::Reverse(thread.last_activity_at));
    Ok(threads)
}
