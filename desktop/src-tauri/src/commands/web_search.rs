use serde::Deserialize;
use tauri::AppHandle;

use crate::orchestrator::web_search::{execute_web_search, WebSearchResponse};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WebSearchArgs {
    pub query: String,
}

pub(crate) async fn web_search_exec(
    app: &AppHandle,
    args: WebSearchArgs,
) -> Result<WebSearchResponse, String> {
    execute_web_search(app, &args.query).await
}

#[tauri::command]
pub async fn web_search(
    app: AppHandle,
    query: String,
) -> Result<WebSearchResponse, String> {
    web_search_exec(&app, WebSearchArgs { query }).await
}
