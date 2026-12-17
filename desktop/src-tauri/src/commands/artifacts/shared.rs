use std::path::{Path, PathBuf};

use serde::Deserialize;
use tauri::AppHandle;

use crate::db::Db;
use crate::orchestrator::emit_artifacts_changed;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListArtifactsArgs {
    pub project_id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArtifactRefArgs {
    pub project_id: i64,
    pub id: String,
}

// A gravação já está no banco; falha ao avisar o front não vira erro para quem chamou.
pub(crate) fn notify_artifacts_changed(app: &AppHandle, project_id: i64) {
    let _ = emit_artifacts_changed(app, project_id);
}

// Caminho relativo parte da pasta do projeto; sem pasta cadastrada, fica como veio.
pub(crate) fn absolutize_in_project(db: &Db, project_id: i64, path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    match db.project(project_id) {
        Ok(project) if !project.path.trim().is_empty() => Path::new(project.path.trim()).join(path),
        _ => path.to_path_buf(),
    }
}
