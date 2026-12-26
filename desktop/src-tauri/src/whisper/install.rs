use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::i18n::{self, locale_from_app};

use super::config::{
    app_whisper_language, find_model_spec, load_config, CallIntent, TranscriptionEngine,
    WHISPER_MODELS,
};
use super::engines::{detect_hex_binary, engine_is_ready};
use super::paths::{
    bin_dir, locate_binary, model_file_path, models_dir, whisper_root_dir, WHISPER_CLI_BIN_NAME,
};

const DOWNLOAD_PROGRESS_EVENT: &str = "whisper://download-progress";

#[cfg(windows)]
const WHISPER_RELEASES_API_URL: &str =
    "https://api.github.com/repos/ggml-org/whisper.cpp/releases?per_page=10";
#[cfg(windows)]
const WHISPER_BIN_ARCHIVE_FALLBACK_URL: &str =
    "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperModelInfo {
    pub id: String,
    pub label: String,
    pub size_mb: u64,
    pub downloaded: bool,
    pub file_size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperStatus {
    pub engine: TranscriptionEngine,
    pub binary_installed: bool,
    pub hex_installed: bool,
    pub hex_path: String,
    pub custom_cli_command: String,
    pub api_url: String,
    pub api_model: String,
    pub api_key: String,
    pub deepgram_api_key: String,
    pub deepgram_model: String,
    pub active_model: String,
    pub language: String,
    pub app_language: String,
    pub live_preview: bool,
    pub microphone_id: String,
    pub call_intent: CallIntent,
    pub ready: bool,
    pub models: Vec<WhisperModelInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperDownloadProgress {
    pub stage: String,
    pub model_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<u8>,
}

pub fn status(app: &AppHandle) -> Result<WhisperStatus, String> {
    let root = whisper_root_dir(app)?;
    let cfg = load_config(app);
    let binary_installed = locate_binary(&root).is_some();

    let mut models = Vec::with_capacity(WHISPER_MODELS.len());
    let mut active_downloaded = false;
    for spec in WHISPER_MODELS {
        let path = model_file_path(&root, spec.id);
        let file_size_bytes = fs::metadata(&path).ok().map(|m| m.len());
        let downloaded = file_size_bytes.is_some_and(|len| len > 1024 * 1024);
        if spec.id == cfg.model && downloaded {
            active_downloaded = true;
        }
        models.push(WhisperModelInfo {
            id: spec.id.to_string(),
            label: spec.label.to_string(),
            size_mb: spec.size_mb,
            downloaded,
            file_size_bytes,
        });
    }

    let hex_installed = detect_hex_binary(&cfg.hex_path).is_some();
    let whisper_ready = binary_installed && active_downloaded;
    let ready = engine_is_ready(&cfg, whisper_ready, hex_installed);

    Ok(WhisperStatus {
        engine: cfg.engine,
        binary_installed,
        hex_installed,
        hex_path: cfg.hex_path,
        custom_cli_command: cfg.custom_cli_command,
        api_url: cfg.api_url,
        api_model: cfg.api_model,
        api_key: cfg.api_key,
        deepgram_api_key: cfg.deepgram_api_key,
        deepgram_model: cfg.deepgram_model,
        active_model: cfg.model,
        language: cfg.language,
        app_language: app_whisper_language(locale_from_app(app)).to_string(),
        live_preview: cfg.live_preview,
        microphone_id: cfg.microphone_id,
        call_intent: cfg.call_intent,
        ready,
        models,
    })
}

pub async fn download_model(app: &AppHandle, model_id: &str) -> Result<WhisperStatus, String> {
    let locale = locale_from_app(app);
    let spec = find_model_spec(model_id)
        .ok_or_else(|| i18n::text(locale, "whisper.unknownModel").to_string())?;

    crate::tls::install_crypto_provider();
    let root = whisper_root_dir(app)?;
    fs::create_dir_all(bin_dir(&root)).map_err(|e| e.to_string())?;
    fs::create_dir_all(models_dir(&root)).map_err(|e| e.to_string())?;

    let client = reqwest::Client::builder()
        .user_agent("Vokia-Desktop/1.0")
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())?;

    if locate_binary(&root).is_none() {
        download_whisper_binary(app, &client, &root, spec.id).await?;
    }

    let model_dest = model_file_path(&root, spec.id);
    if !model_dest.is_file() {
        download_file_with_progress(app, &client, spec.url, &model_dest, "model", spec.id).await?;
    }

    status(app)
}

#[cfg(windows)]
async fn resolve_whisper_bin_archive_url(client: &reqwest::Client) -> String {
    let Ok(resp) = client
        .get(WHISPER_RELEASES_API_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    else {
        return WHISPER_BIN_ARCHIVE_FALLBACK_URL.to_string();
    };
    let Ok(releases) = resp.json::<serde_json::Value>().await else {
        return WHISPER_BIN_ARCHIVE_FALLBACK_URL.to_string();
    };
    let Some(items) = releases.as_array() else {
        return WHISPER_BIN_ARCHIVE_FALLBACK_URL.to_string();
    };
    for release in items {
        let Some(assets) = release.get("assets").and_then(|v| v.as_array()) else {
            continue;
        };
        for asset in assets {
            let name = asset.get("name").and_then(|v| v.as_str());
            let url = asset.get("browser_download_url").and_then(|v| v.as_str());
            if name == Some("whisper-bin-x64.zip") {
                if let Some(found) = url {
                    return found.to_string();
                }
            }
        }
    }
    WHISPER_BIN_ARCHIVE_FALLBACK_URL.to_string()
}

#[cfg(windows)]
async fn download_whisper_binary(
    app: &AppHandle,
    client: &reqwest::Client,
    root: &Path,
    model_id: &str,
) -> Result<(), String> {
    let zip_path = bin_dir(root).join("whisper-bin-x64.zip");
    let archive_url = resolve_whisper_bin_archive_url(client).await;
    download_file_with_progress(app, client, &archive_url, &zip_path, "binary", model_id).await?;

    let bytes = fs::read(&zip_path).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&zip_path);
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let target_dir = bin_dir(root);

    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let Ok(entry_name) = entry.name() else {
            continue;
        };
        let Some(file_name) = Path::new(entry_name.as_ref())
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        if !(file_name.ends_with(".exe") || file_name.ends_with(".dll")) {
            continue;
        }
        let dest = target_dir.join(file_name);
        let mut out = fs::File::create(&dest).map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        out.write_all(&buf).map_err(|e| e.to_string())?;
    }

    if !target_dir.join(WHISPER_CLI_BIN_NAME).is_file() {
        let locale = locale_from_app(app);
        return Err(i18n::text(locale, "whisper.extractBinaryFailed").to_string());
    }
    Ok(())
}

#[cfg(not(windows))]
async fn download_whisper_binary(
    app: &AppHandle,
    _client: &reqwest::Client,
    _root: &Path,
    _model_id: &str,
) -> Result<(), String> {
    let locale = locale_from_app(app);
    Err(i18n::text(locale, "whisper.installOnPath").to_string())
}

async fn download_file_with_progress(
    app: &AppHandle,
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    stage: &str,
    model_id: &str,
) -> Result<(), String> {
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;

    let total_bytes = response.content_length();
    let part_path = dest.with_extension("part");
    let mut file = fs::File::create(&part_path).map_err(|e| e.to_string())?;
    let mut downloaded_bytes: u64 = 0;
    let mut last_emit = Instant::now();

    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        downloaded_bytes += chunk.len() as u64;
        if last_emit.elapsed().as_millis() >= 120 {
            emit_progress(app, stage, model_id, downloaded_bytes, total_bytes);
            last_emit = Instant::now();
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);

    fs::rename(&part_path, dest).map_err(|e| e.to_string())?;
    emit_progress(app, stage, model_id, downloaded_bytes, total_bytes);
    Ok(())
}

fn emit_progress(
    app: &AppHandle,
    stage: &str,
    model_id: &str,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
) {
    let percent = total_bytes
        .filter(|&total| total > 0)
        .map(|total| ((downloaded_bytes.saturating_mul(100)) / total).min(100) as u8);
    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        WhisperDownloadProgress {
            stage: stage.to_string(),
            model_id: model_id.to_string(),
            downloaded_bytes,
            total_bytes,
            percent,
        },
    );
}

pub fn delete_model(app: &AppHandle, model_id: &str) -> Result<WhisperStatus, String> {
    let locale = locale_from_app(app);
    if find_model_spec(model_id).is_none() {
        return Err(i18n::text(locale, "whisper.unknownModel").to_string());
    }
    let root = whisper_root_dir(app)?;
    let path = model_file_path(&root, model_id);
    if path.is_file() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    status(app)
}
