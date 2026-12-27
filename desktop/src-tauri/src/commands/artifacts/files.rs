use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use super::os_open::spawn_os_open;
use super::shared::{absolutize_in_project, artifact_files_dir, is_zip, notify_artifacts_changed, ArtifactRefArgs, ZIP_EXTENSION};
use crate::commands::prototype::prototype_in_archive;
use crate::db::{ArtifactDetail, ArtifactDocument, ArtifactDocumentPatch, DbError, DbState};
use crate::i18n::{self, locale_from_app, locale_from_db, Locale};

const PLAN_FILE_FILTER_NAME: &str = "Markdown";
const IMPORT_FILTER_NAME: &str = "Markdown, TXT, ZIP";
const PLAN_SAVE_EXTENSIONS: [&str; 1] = ["md"];
const IMPORT_EXTENSIONS: [&str; 3] = ["md", "txt", ZIP_EXTENSION];
const PLAN_IMPORT_MAX_BYTES: u64 = 200_000;

#[derive(Serialize)]
pub struct PrototypeArchive {
    pub path: String,
    pub title: String,
}

#[derive(Serialize)]
pub struct ImportFile {
    pub name: String,
    pub text: String,
    pub prototype: Option<PrototypeArchive>,
}

pub(crate) fn read_import_file(locale: Locale, path: &Path) -> Result<ImportFile, String> {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    if is_zip(&name) {
        let title = prototype_in_archive(locale, path)?;
        let prototype = Some(PrototypeArchive { path: path.to_string_lossy().into_owned(), title });
        return Ok(ImportFile { name, text: String::new(), prototype });
    }
    let size = fs::metadata(path).map_err(|error| error.to_string())?.len();
    if size > PLAN_IMPORT_MAX_BYTES {
        return Err(DbError::PlanFileTooLarge {
            max: PLAN_IMPORT_MAX_BYTES as usize,
        }
        .to_string());
    }
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let text = String::from_utf8(bytes).map_err(|_| DbError::PlanFileNotText.to_string())?;
    Ok(ImportFile { name, text, prototype: None })
}

fn artifact_file_path(app: &AppHandle, args: ArtifactRefArgs) -> Result<PathBuf, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let detail = db
        .get_artifact(args.project_id, &args.id)
        .map_err(|error| error.to_string())?;
    let locale = locale_from_db(db);
    let raw = match detail {
        ArtifactDetail::Document(doc) => doc.file_path,
        ArtifactDetail::Plan(_) => None,
    }
    .ok_or_else(|| i18n::text(locale, "commandsExt.artifacts.notLocalFile").to_string())?;
    let resolved = absolutize_in_project(db, args.project_id, &PathBuf::from(raw));
    if !resolved.exists() {
        return Err(i18n::format(
            locale,
            "commandsExt.artifacts.fileNotFound",
            &[("path", &resolved.display().to_string())],
        ));
    }
    Ok(resolved)
}

pub(crate) fn open_artifact_file_exec(
    app: &AppHandle,
    args: ArtifactRefArgs,
) -> Result<(), String> {
    spawn_os_open(&artifact_file_path(app, args)?, false)
}

pub(crate) fn reveal_artifact_file_exec(
    app: &AppHandle,
    args: ArtifactRefArgs,
) -> Result<(), String> {
    spawn_os_open(&artifact_file_path(app, args)?, true)
}

// None quando o usuário cancela o diálogo.
#[tauri::command]
pub async fn save_plan_markdown(
    app: AppHandle,
    suggested_name: String,
    content: String,
) -> Result<Option<String>, String> {
    let Some(chosen) = app
        .dialog()
        .file()
        .add_filter(PLAN_FILE_FILTER_NAME, &PLAN_SAVE_EXTENSIONS)
        .set_file_name(&suggested_name)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = chosen.into_path().map_err(|error| error.to_string())?;
    fs::write(&path, content).map_err(|error| error.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn pick_import_file(app: AppHandle) -> Result<Option<ImportFile>, String> {
    let Some(chosen) = app
        .dialog()
        .file()
        .add_filter(IMPORT_FILTER_NAME, &IMPORT_EXTENSIONS)
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = chosen.into_path().map_err(|error| error.to_string())?;
    read_import_file(locale_from_app(&app), &path).map(Some)
}

#[tauri::command]
pub async fn pick_artifact_file(app: AppHandle) -> Result<Option<String>, String> {
    let Some(chosen) = app.dialog().file().blocking_pick_file() else {
        return Ok(None);
    };
    let path = chosen.into_path().map_err(|error| error.to_string())?;
    let _ = app.asset_protocol_scope().allow_file(&path);
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn open_artifact_file(app: AppHandle, project_id: i64, id: String) -> Result<(), String> {
    open_artifact_file_exec(&app, ArtifactRefArgs { project_id, id })
}

#[tauri::command]
pub fn reveal_artifact_file(app: AppHandle, project_id: i64, id: String) -> Result<(), String> {
    reveal_artifact_file_exec(&app, ArtifactRefArgs { project_id, id })
}

// Copia um arquivo temporário (ex.: de worktree) para a pasta permanente de artefatos do Vokia e atualiza o documento.
#[tauri::command]
pub fn persist_artifact_file(
    app: AppHandle,
    project_id: i64,
    id: String,
) -> Result<ArtifactDocument, String> {
    let source = artifact_file_path(
        &app,
        ArtifactRefArgs {
            project_id,
            id: id.clone(),
        },
    )?;
    let dest_dir = artifact_files_dir(&app, project_id)?;
    fs::create_dir_all(&dest_dir).map_err(|error| error.to_string())?;

    let original_name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "artifact".to_string());
    let safe_id: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let dest = dest_dir.join(format!("{safe_id}-{original_name}"));
    if source != dest {
        fs::copy(&source, &dest).map_err(|error| error.to_string())?;
    }
    let _ = app.asset_protocol_scope().allow_file(&dest);
    let dest_str = dest.to_string_lossy().into_owned();

    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let patch = ArtifactDocumentPatch {
        title: None,
        summary: None,
        body: None,
        file_path: Some(dest_str),
        tags: None,
        tabs: None,
        group_id: None,
        expected_updated_at: None,
    };
    let document = db
        .update_artifact_document(project_id, &id, patch)
        .map_err(|error| error.to_string())?;
    notify_artifacts_changed(&app, project_id);
    Ok(document)
}
