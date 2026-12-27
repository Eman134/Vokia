use std::path::{Component, Path, PathBuf};

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::Db;
use crate::i18n::{self, Locale};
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

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

// Quando chamado por agente, impede traversal (`..`) ou caminho fora da raiz real do projeto.
pub(crate) fn resolve_contained_in_project(
    db: &Db,
    project_id: i64,
    path: &Path,
    locale: Locale,
) -> Result<PathBuf, String> {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(i18n::text(locale, "commands.workspaceTree.outsideRoot").to_string());
    }
    let resolved = absolutize_in_project(db, project_id, path);
    let Ok(project) = db.project(project_id) else {
        return Ok(resolved);
    };
    let raw_root = project.path.trim();
    if raw_root.is_empty() {
        return Ok(resolved);
    }
    let root_path = Path::new(raw_root);
    if !root_path.exists() {
        return Ok(resolved);
    }
    let canonical_root = root_path
        .canonicalize()
        .unwrap_or_else(|_| normalize_lexical(root_path));
    // Rejeita symlinks quebrados (dangling) apontando para fora do projeto.
    if let Ok(meta) = std::fs::symlink_metadata(&resolved) {
        if meta.file_type().is_symlink() && !resolved.exists() {
            return Err(i18n::text(locale, "commands.workspaceTree.folderOutsideProject").to_string());
        }
    }
    let candidate = if resolved.exists() {
        resolved
            .canonicalize()
            .unwrap_or_else(|_| normalize_lexical(&resolved))
    } else {
        // Canonicaliza o ancestral existente mais próximo para bloquear escape via symlink.
        let mut ancestor = resolved.as_path();
        let mut tail = Vec::new();
        while !ancestor.exists() {
            let Some(name) = ancestor.file_name() else {
                break;
            };
            tail.push(name.to_os_string());
            let Some(parent) = ancestor.parent() else {
                break;
            };
            ancestor = parent;
        }
        let mut base = ancestor
            .canonicalize()
            .unwrap_or_else(|_| normalize_lexical(ancestor));
        for segment in tail.into_iter().rev() {
            base.push(segment);
        }
        normalize_lexical(&base)
    };
    if !candidate.starts_with(&canonical_root) {
        return Err(i18n::text(locale, "commands.workspaceTree.folderOutsideProject").to_string());
    }
    Ok(candidate)
}

pub(crate) const ZIP_EXTENSION: &str = "zip";

pub(crate) fn is_zip(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|extension| extension.eq_ignore_ascii_case(ZIP_EXTENSION))
}
