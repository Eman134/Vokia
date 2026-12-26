use std::path::PathBuf;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{self, locale_from_app};
use crate::whisper::{self, TranscribeResult, WhisperStatus};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WhisperModelArgs {
    pub model: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TranscribeAudioArgs {
    #[serde(default)]
    pub project_id: Option<i64>,
    pub audio_base64: Option<String>,
    pub file_path: Option<String>,
    pub attachment_id: Option<String>,
    pub hint_ext: Option<String>,
    pub model: Option<String>,
    pub language: Option<String>,
}

pub(crate) fn whisper_status_exec(app: &AppHandle) -> Result<WhisperStatus, String> {
    whisper::status(app)
}

pub(crate) async fn whisper_download_exec(
    app: &AppHandle,
    args: WhisperModelArgs,
) -> Result<WhisperStatus, String> {
    whisper::download_model(app, &args.model).await
}

pub(crate) fn whisper_delete_model_exec(
    app: &AppHandle,
    args: WhisperModelArgs,
) -> Result<WhisperStatus, String> {
    whisper::delete_model(app, &args.model)
}

pub(crate) async fn transcribe_audio_exec(
    app: &AppHandle,
    args: TranscribeAudioArgs,
) -> Result<TranscribeResult, String> {
    let locale = locale_from_app(app);
    if let Some(encoded) = args.audio_base64.as_deref() {
        let bytes = STANDARD.decode(encoded).map_err(|e| {
            let err = e.to_string();
            i18n::format(locale, "commands.transcription.invalidBase64", &[("error", &err)])
        })?;
        return whisper::transcribe_audio_bytes(
            app,
            &bytes,
            args.hint_ext.as_deref(),
            args.model.as_deref(),
            args.language.as_deref(),
        )
        .await;
    }

    if let Some(attachment_id) = args.attachment_id.as_deref() {
        let path = {
            let state = app.state::<DbState>();
            let db = state.require().map_err(|e| e.to_string())?;
            let found = match args.project_id {
                Some(pid) => db
                    .find_attachments(pid, &[attachment_id.to_string()])
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .next(),
                None => db
                    .find_attachment_by_id(attachment_id)
                    .map_err(|e| e.to_string())?,
            }
            .ok_or_else(|| {
                i18n::text(locale, "commands.transcription.attachmentNotFound").to_string()
            })?;
            PathBuf::from(found.path)
        };
        return whisper::transcribe_file(
            app,
            &path,
            args.model.as_deref(),
            args.language.as_deref(),
        )
        .await;
    }

    if let Some(path) = args.file_path.as_deref() {
        let target = validate_transcribe_file_path(app, args.project_id, path, locale)?;
        return whisper::transcribe_file(
            app,
            &target,
            args.model.as_deref(),
            args.language.as_deref(),
        )
        .await;
    }

    Err(i18n::text(locale, "commands.transcription.missingInput").to_string())
}

fn validate_transcribe_file_path(
    app: &AppHandle,
    project_id: Option<i64>,
    raw_path: &str,
    locale: crate::i18n::Locale,
) -> Result<PathBuf, String> {
    let Some(pid) = project_id else {
        return Ok(PathBuf::from(raw_path));
    };
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let project_dir = PathBuf::from(db.project(pid).map_err(|e| e.to_string())?.path);
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let attachments =
        crate::attachments::project_dir(&data_dir, pid).map_err(|e| e.to_string())?;
    let roots = [
        project_dir.clone(),
        attachments,
        crate::projects::worktree::project_worktrees_dir(&data_dir, pid),
    ];
    crate::reader::resolve_project_file(raw_path, &project_dir, &roots, locale)
}

#[tauri::command]
pub fn whisper_status(app: AppHandle) -> Result<WhisperStatus, String> {
    whisper_status_exec(&app)
}

#[tauri::command]
pub async fn whisper_download(app: AppHandle, model: String) -> Result<WhisperStatus, String> {
    whisper_download_exec(&app, WhisperModelArgs { model }).await
}

#[tauri::command]
pub fn whisper_delete_model(app: AppHandle, model: String) -> Result<WhisperStatus, String> {
    whisper_delete_model_exec(&app, WhisperModelArgs { model })
}

#[tauri::command]
pub async fn transcribe_audio(
    app: AppHandle,
    audio_base64: Option<String>,
    file_path: Option<String>,
    attachment_id: Option<String>,
    hint_ext: Option<String>,
    model: Option<String>,
    language: Option<String>,
) -> Result<TranscribeResult, String> {
    transcribe_audio_exec(
        &app,
        TranscribeAudioArgs {
            project_id: None,
            audio_base64,
            file_path,
            attachment_id,
            hint_ext,
            model,
            language,
        },
    )
    .await
}
