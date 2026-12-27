use std::path::{Path, PathBuf};

use serde::Deserialize;
use tauri::{AppHandle, Manager};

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

// Pasta permanente dos arquivos que o Vokia copia para virarem artefato.
pub(crate) fn artifact_files_dir(app: &AppHandle, project_id: i64) -> Result<PathBuf, String> {
    let data_dir = app.path().app_data_dir().map_err(|error| error.to_string())?;
    Ok(data_dir.join("artifacts").join(project_id.to_string()))
}

// Apaga só a cópia que o Vokia fez; arquivo do usuário ou ainda citado por outro artefato (uma duplicata) fica.
pub(crate) fn remove_unused_copy(app: &AppHandle, db: &Db, project_id: i64, path: &str) {
    let owned = artifact_files_dir(app, project_id)
        .ok()
        .and_then(|dir| dir.canonicalize().ok())
        .zip(Path::new(path).canonicalize().ok())
        .is_some_and(|(dir, file)| file.starts_with(dir));
    let still_used = db
        .list_artifact_summaries(project_id)
        .map_or(true, |summaries| summaries.iter().any(|summary| summary.file_path.as_deref() == Some(path)));
    if owned && !still_used {
        let _ = std::fs::remove_file(path);
    }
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

pub(crate) const ZIP_EXTENSION: &str = "zip";

pub(crate) fn is_zip(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|extension| extension.eq_ignore_ascii_case(ZIP_EXTENSION))
}
