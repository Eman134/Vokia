use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::shared::ProjectIdArgs;
use crate::db::DbState;
use crate::orchestrator::project_instructions::{root_instructions, ROOT_INSTRUCTIONS_MAX_CHARS};

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInstructionsStatus {
    pub file: String,
    pub chars: usize,
    pub limit: usize,
    pub truncated: bool,
    pub omitted_sections: Vec<String>,
}

pub(crate) fn project_instructions_status_exec(
    app: &AppHandle,
    args: ProjectIdArgs,
) -> Result<Vec<ProjectInstructionsStatus>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let project = db.project(args.project_id).map_err(|error| error.to_string())?;
    if project.path.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(root_instructions(Path::new(&project.path))
        .into_iter()
        .map(|(file, excerpt)| ProjectInstructionsStatus {
            file: file.to_string(),
            chars: excerpt.total_chars,
            limit: ROOT_INSTRUCTIONS_MAX_CHARS,
            truncated: excerpt.truncated,
            omitted_sections: excerpt.omitted,
        })
        .collect())
}

#[tauri::command]
pub fn project_instructions_status(app: AppHandle, project_id: i64) -> Result<Vec<ProjectInstructionsStatus>, String> {
    project_instructions_status_exec(&app, ProjectIdArgs { project_id })
}
