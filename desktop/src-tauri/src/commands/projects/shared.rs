use serde::Deserialize;

use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectIdArgs {
    pub project_id: i64,
}

pub(in crate::commands) async fn stop_project_work(state: &AppState, project_id: i64) {
    state.continuations.cancel_project(project_id);
    state.permissions.deny_project(project_id);
    state.sessions.close_project(project_id).await;
}
