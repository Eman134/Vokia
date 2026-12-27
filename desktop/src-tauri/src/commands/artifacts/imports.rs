use std::fs;

use tauri::ipc::Request;
use tauri::{AppHandle, Manager};

use super::shared::{artifact_files_dir, is_zip, notify_artifacts_changed};
use crate::attachments::sanitize_name;
use crate::commands::attachments::{body_bytes, upload_target};
use crate::commands::prototype::import_archived_prototype;
use crate::db::{ArtifactDocument, DbState, NewArtifactDocument, KIND_FILE};
use crate::i18n::{self, locale_from_app};
use crate::mcp::random_hex;
use crate::orchestrator::web_search::truncate_chars;

// Igual a ARTIFACT_IMPORT_MAX_BYTES do front, que recusa antes de ler o arquivo inteiro na memória.
const ARTIFACT_IMPORT_MAX_BYTES: usize = 100 * 1024 * 1024;
const TITLE_MAX_CHARS: usize = 200;
const FILE_PREFIX_BYTES: usize = 4;

// O arquivo solto na página chega como bytes, sem caminho: a cópia do Vokia passa a ser o original do artefato.
#[tauri::command]
pub async fn import_artifact_file(app: AppHandle, request: Request<'_>) -> Result<ArtifactDocument, String> {
    let locale = locale_from_app(&app);
    let bytes = body_bytes(request.body())
        .ok_or_else(|| i18n::text(locale, "attachments.errors.binaryBodyExpected").to_string())?;
    let (project_id, name) = upload_target(&request, locale)?;
    if bytes.is_empty() {
        return Err(i18n::format(locale, "commandsExt.artifacts.importEmpty", &[("name", &name)]));
    }
    if bytes.len() > ARTIFACT_IMPORT_MAX_BYTES {
        return Err(i18n::format(locale, "commandsExt.artifacts.importTooLarge", &[("name", &name)]));
    }
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.project(project_id).map_err(|error| error.to_string())?;
    if is_zip(&name) {
        if let Some(prototype) = import_archived_prototype(&app, project_id, &name, &bytes) {
            return prototype;
        }
    }

    let dir = artifact_files_dir(&app, project_id)?;
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let prefix = random_hex(FILE_PREFIX_BYTES).map_err(|error| error.to_string())?;
    let target = dir.join(format!("{prefix}-{}", sanitize_name(&name)));
    fs::write(&target, &bytes).map_err(|error| error.to_string())?;

    let created = db.create_artifact_document(
        project_id,
        NewArtifactDocument {
            kind: KIND_FILE.to_string(),
            title: truncate_chars(&name, TITLE_MAX_CHARS),
            file_path: Some(target.to_string_lossy().into_owned()),
            ..NewArtifactDocument::default()
        },
    );
    let document = created.map_err(|error| {
        let _ = fs::remove_file(&target);
        error.to_string()
    })?;
    let _ = app.asset_protocol_scope().allow_file(&target);
    notify_artifacts_changed(&app, project_id);
    Ok(document)
}
