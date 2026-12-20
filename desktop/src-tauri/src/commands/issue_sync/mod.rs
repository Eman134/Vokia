mod close;
mod import;
mod linear_key;
mod settings;
mod workspace;

pub(crate) use close::schedule_issue_close;
pub(crate) use import::*;
pub(crate) use linear_key::*;
pub(crate) use settings::*;
pub(crate) use workspace::*;

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::db::{DbState, ProjectCardSettings};

pub(super) struct ProjectTracking {
    pub(super) project_dir: PathBuf,
    pub(super) settings: ProjectCardSettings,
}

pub(super) fn load_tracking(app: &AppHandle, project_id: i64) -> Result<ProjectTracking, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let project = db.project(project_id).map_err(|error| error.to_string())?;
    let settings = db.card_settings(project_id).map_err(|error| error.to_string())?;
    Ok(ProjectTracking {
        project_dir: PathBuf::from(project.path),
        settings,
    })
}
