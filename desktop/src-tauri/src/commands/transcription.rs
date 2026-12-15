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
            let found = db
                .find_attachment_by_id(attachment_id)
                .map_err(|e| e.to_string())?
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
        return whisper::transcribe_file(
            app,
            &PathBuf::from(path),
            args.model.as_deref(),
            args.language.as_deref(),
        )
        .await;
    }

    Err(i18n::text(locale, "commands.transcription.missingInput").to_string())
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
