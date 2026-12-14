use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tauri::{AppHandle, Emitter, Manager};
use tokio::process::Command;

use crate::db::{DbState, SETTING_WHISPER_CONFIG};
use crate::i18n::{locale_from_app, tr};
use crate::silent_process::resolve_direct_executable;

#[cfg(windows)]
use crate::silent_process::CREATE_NO_WINDOW;

const WHISPER_DIR: &str = "whisper";
const WHISPER_BIN_DIR: &str = "bin";
const WHISPER_MODELS_DIR: &str = "models";
const DOWNLOAD_PROGRESS_EVENT: &str = "whisper://download-progress";

#[cfg(windows)]
const WHISPER_CLI_BIN_NAME: &str = "whisper-cli.exe";
#[cfg(not(windows))]
const WHISPER_CLI_BIN_NAME: &str = "whisper-cli";

#[cfg(windows)]
const WHISPER_RELEASES_API_URL: &str =
    "https://api.github.com/repos/ggml-org/whisper.cpp/releases?per_page=10";
#[cfg(windows)]
const WHISPER_BIN_ARCHIVE_FALLBACK_URL: &str =
    "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip";

const DEFAULT_MODEL_ID: &str = "base";
const DEFAULT_LANGUAGE: &str = "auto";
const VALID_LANGUAGES: &[&str] = &["auto", "pt", "en", "es"];

#[derive(Debug, Clone, Copy)]
pub struct WhisperModelSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub size_mb: u64,
    pub url: &'static str,
}

pub const WHISPER_MODELS: &[WhisperModelSpec] = &[
    WhisperModelSpec {
        id: "tiny",
        label: "Tiny",
        size_mb: 75,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
    },
    WhisperModelSpec {
        id: "base",
        label: "Base",
        size_mb: 142,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
    },
    WhisperModelSpec {
        id: "small",
        label: "Small",
        size_mb: 466,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
    },
    WhisperModelSpec {
        id: "medium",
        label: "Medium",
        size_mb: 1500,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
    },
    WhisperModelSpec {
        id: "large-v3-turbo",
        label: "Large v3 Turbo",
        size_mb: 1620,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo.bin",
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperConfig {
    pub model: String,
    pub language: String,
    #[serde(default = "default_true")]
    pub live_preview: bool,
}

fn default_true() -> bool {
    true
}

impl Default for WhisperConfig {
    fn default() -> Self {
        Self {
            model: DEFAULT_MODEL_ID.to_string(),
            language: DEFAULT_LANGUAGE.to_string(),
            live_preview: true,
        }
    }
}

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
    pub binary_installed: bool,
    pub active_model: String,
    pub language: String,
    pub live_preview: bool,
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscribeResult {
    pub text: String,
    pub duration_ms: u64,
    pub model: String,
    pub language: String,
}

pub fn find_model_spec(id: &str) -> Option<&'static WhisperModelSpec> {
    WHISPER_MODELS.iter().find(|spec| spec.id == id)
}

pub fn normalize_language(lang: Option<&str>) -> String {
    let candidate = lang.unwrap_or(DEFAULT_LANGUAGE).trim().to_lowercase();
    if VALID_LANGUAGES.contains(&candidate.as_str()) {
        candidate
    } else {
        DEFAULT_LANGUAGE.to_string()
    }
}

pub fn load_config(app: &AppHandle) -> WhisperConfig {
    let state = app.state::<DbState>();
    let Ok(db) = state.require() else {
        return WhisperConfig::default();
    };
    let Ok(settings) = db.load_settings() else {
        return WhisperConfig::default();
    };
    let Some(raw) = settings.get(SETTING_WHISPER_CONFIG) else {
        return WhisperConfig::default();
    };
    let mut parsed: WhisperConfig = serde_json::from_str(raw).unwrap_or_default();
    if find_model_spec(&parsed.model).is_none() {
        parsed.model = DEFAULT_MODEL_ID.to_string();
    }
    parsed.language = normalize_language(Some(&parsed.language));
    parsed
}

fn whisper_root_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join(WHISPER_DIR))
        .map_err(|error| error.to_string())
}

fn bin_dir(root: &Path) -> PathBuf {
    root.join(WHISPER_BIN_DIR)
}

fn models_dir(root: &Path) -> PathBuf {
    root.join(WHISPER_MODELS_DIR)
}

fn model_file_path(root: &Path, model_id: &str) -> PathBuf {
    models_dir(root).join(format!("ggml-{model_id}.bin"))
}

fn locate_binary(root: &Path) -> Option<PathBuf> {
    let local = bin_dir(root).join(WHISPER_CLI_BIN_NAME);
    if local.is_file() {
        return Some(local);
    }
    which::which("whisper-cli").ok()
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

    Ok(WhisperStatus {
        binary_installed,
        active_model: cfg.model,
        language: cfg.language,
        live_preview: cfg.live_preview,
        ready: binary_installed && active_downloaded,
        models,
    })
}

pub async fn download_model(app: &AppHandle, model_id: &str) -> Result<WhisperStatus, String> {
    let locale = locale_from_app(app);
    let spec = find_model_spec(model_id).ok_or_else(|| {
        tr(
            locale,
            "Modelo Whisper desconhecido.",
            "Unknown Whisper model.",
        )
        .to_string()
    })?;

    crate::tls::install_crypto_provider();
    let root = whisper_root_dir(app)?;
    fs::create_dir_all(bin_dir(&root)).map_err(|e| e.to_string())?;
    fs::create_dir_all(models_dir(&root)).map_err(|e| e.to_string())?;

    let client = reqwest::Client::builder()
        .user_agent("Vokia-Desktop/1.0")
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
    download_file_with_progress(
        app,
        client,
        &archive_url,
        &zip_path,
        "binary",
        model_id,
    )
    .await?;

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
        return Err(tr(
            locale,
            "Não foi possível extrair whisper-cli.exe do pacote baixado.",
            "Could not extract whisper-cli.exe from downloaded archive.",
        )
        .to_string());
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
    Err(tr(
        locale,
        "Instale o `whisper-cli` (whisper.cpp) no PATH do sistema para usar transcrição neste sistema operacional.",
        "Install `whisper-cli` (whisper.cpp) on your system PATH to use transcription on this OS.",
    )
    .to_string())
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
        return Err(tr(
            locale,
            "Modelo Whisper desconhecido.",
            "Unknown Whisper model.",
        )
        .to_string());
    }
    let root = whisper_root_dir(app)?;
    let path = model_file_path(&root, model_id);
    if path.is_file() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    status(app)
}

pub fn is_wav_16k_mono_pcm16(bytes: &[u8]) -> bool {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return false;
    }
    if &bytes[12..16] != b"fmt " {
        return false;
    }
    let audio_format = u16::from_le_bytes([bytes[20], bytes[21]]);
    let channels = u16::from_le_bytes([bytes[22], bytes[23]]);
    let sample_rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let bits_per_sample = u16::from_le_bytes([bytes[34], bytes[35]]);
    audio_format == 1 && channels == 1 && sample_rate == 16_000 && bits_per_sample == 16
}

pub fn encode_wav_pcm16(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let int16 = if clamped < 0.0 {
            (clamped * 32768.0).round() as i16
        } else {
            (clamped * 32767.0).round() as i16
        };
        out.extend_from_slice(&int16.to_le_bytes());
    }
    out
}

fn downsample_to_16k(samples: &[f32], input_rate: u32) -> Vec<f32> {
    if input_rate == 16_000 || samples.is_empty() {
        return samples.to_vec();
    }
    let ratio = input_rate as f64 / 16_000.0;
    let out_len = ((samples.len() as f64 / ratio).round() as usize).max(1);
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let start = (i as f64 * ratio).floor() as usize;
        let end = (((i + 1) as f64 * ratio).floor() as usize).min(samples.len());
        if end <= start {
            out.push(samples[start.min(samples.len() - 1)]);
        } else {
            let sum: f32 = samples[start..end].iter().sum();
            out.push(sum / (end - start) as f32);
        }
    }
    out
}

fn append_mono_f32(decoded: &AudioBufferRef<'_>, out: &mut Vec<f32>) {
    let frames = decoded.frames();
    let channels = decoded.spec().channels.count().max(1);
    let inv = 1.0 / channels as f32;
    let start = out.len();
    out.resize(start + frames, 0.0);

    match decoded {
        AudioBufferRef::F32(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += s * inv;
                }
            }
        }
        AudioBufferRef::S16(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += (s as f32 / 32768.0) * inv;
                }
            }
        }
        AudioBufferRef::S32(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += (s as f32 / 2_147_483_648.0) * inv;
                }
            }
        }
        AudioBufferRef::U8(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += ((s as f32 - 128.0) / 128.0) * inv;
                }
            }
        }
        AudioBufferRef::S24(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += (s.inner() as f32 / 8_388_608.0) * inv;
                }
            }
        }
        AudioBufferRef::F64(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += (s as f32) * inv;
                }
            }
        }
        AudioBufferRef::U16(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += ((s as f32 - 32768.0) / 32768.0) * inv;
                }
            }
        }
        AudioBufferRef::U24(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += ((s.inner() as f32 - 8_388_608.0) / 8_388_608.0) * inv;
                }
            }
        }
        AudioBufferRef::U32(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += ((s as f32 - 2_147_483_648.0) / 2_147_483_648.0) * inv;
                }
            }
        }
        AudioBufferRef::S8(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += (s as f32 / 128.0) * inv;
                }
            }
        }
    }
}

pub fn decode_with_symphonia_to_wav16k(
    bytes: &[u8],
    hint_ext: Option<&str>,
) -> Result<Vec<u8>, String> {
    let cursor = Cursor::new(bytes.to_vec());
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = hint_ext {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| e.to_string())?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "no_audio_track".to_string())?;
    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(16_000);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| e.to_string())?;

    let mut mono = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(pkt) => pkt,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(err) => return Err(err.to_string()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => append_mono_f32(&decoded, &mut mono),
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => return Err(err.to_string()),
        }
    }

    if mono.is_empty() {
        return Err("empty_decoded_audio".to_string());
    }
    let resampled = downsample_to_16k(&mono, sample_rate);
    Ok(encode_wav_pcm16(&resampled, 16_000))
}

async fn transcode_with_ffmpeg_to_wav16k(
    bytes: &[u8],
    hint_ext: Option<&str>,
) -> Result<Vec<u8>, String> {
    let ffmpeg = which::which("ffmpeg").map_err(|_| "ffmpeg_not_found".to_string())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let ext = hint_ext.unwrap_or("audio");
    let in_path = std::env::temp_dir().join(format!("vokia-in-{nonce}.{ext}"));
    let out_path = std::env::temp_dir().join(format!("vokia-out-{nonce}.wav"));
    fs::write(&in_path, bytes).map_err(|e| e.to_string())?;
    let _in_guard = TempWavGuard(in_path.clone());
    let _out_guard = TempWavGuard(out_path.clone());

    let resolved = resolve_direct_executable(&ffmpeg);
    let mut cmd = Command::new(&resolved.program);
    if !resolved.prefix_args.is_empty() {
        cmd.args(&resolved.prefix_args);
    }
    cmd.args([
        "-y",
        "-i",
        &in_path.to_string_lossy(),
        "-ar",
        "16000",
        "-ac",
        "1",
        "-c:a",
        "pcm_s16le",
        &out_path.to_string_lossy(),
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().await.map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    fs::read(&out_path).map_err(|e| e.to_string())
}

pub async fn ensure_wav_16k_mono(
    app: &AppHandle,
    bytes: &[u8],
    hint_ext: Option<&str>,
) -> Result<Vec<u8>, String> {
    if is_wav_16k_mono_pcm16(bytes) {
        return Ok(bytes.to_vec());
    }
    if let Ok(wav) = decode_with_symphonia_to_wav16k(bytes, hint_ext) {
        return Ok(wav);
    }
    if let Ok(wav) = transcode_with_ffmpeg_to_wav16k(bytes, hint_ext).await {
        return Ok(wav);
    }
    let locale = locale_from_app(app);
    Err(tr(
        locale,
        "Formato de áudio não suportado ou arquivo corrompido. Formatos suportados: WAV, MP3, OGG, FLAC, AAC, M4A (ou OPUS/WEBM com ffmpeg).",
        "Unsupported audio format or corrupted file. Supported formats: WAV, MP3, OGG, FLAC, AAC, M4A (or OPUS/WEBM with ffmpeg).",
    )
    .to_string())
}

pub fn build_whisper_args(model_path: &Path, wav_path: &Path, language: &str) -> Vec<String> {
    let mut args = vec![
        "-m".to_string(),
        model_path.to_string_lossy().into_owned(),
        "-f".to_string(),
        wav_path.to_string_lossy().into_owned(),
        "-nt".to_string(),
        "--no-prints".to_string(),
    ];
    if language != "auto" {
        args.push("-l".to_string());
        args.push(language.to_string());
    } else {
        args.push("-l".to_string());
        args.push("auto".to_string());
    }
    args
}

struct TempWavGuard(PathBuf);

impl Drop for TempWavGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub async fn transcribe_audio_bytes(
    app: &AppHandle,
    audio_bytes: &[u8],
    hint_ext: Option<&str>,
    model_override: Option<&str>,
    language_override: Option<&str>,
) -> Result<TranscribeResult, String> {
    let locale = locale_from_app(app);
    let wav_bytes = ensure_wav_16k_mono(app, audio_bytes, hint_ext).await?;

    let root = whisper_root_dir(app)?;
    let bin_path = locate_binary(&root).ok_or_else(|| {
        tr(
            locale,
            "Whisper não instalado. Baixe um modelo em Configurações › Voz e transcrição.",
            "Whisper is not installed. Download a model in Settings › Voice & transcription.",
        )
        .to_string()
    })?;

    let cfg = load_config(app);
    let model_id = model_override
        .filter(|id| find_model_spec(id).is_some())
        .unwrap_or(&cfg.model)
        .to_string();
    let language = language_override
        .map(|l| normalize_language(Some(l)))
        .unwrap_or(cfg.language);

    let model_path = model_file_path(&root, &model_id);
    if !model_path.is_file() {
        return Err(tr(
            locale,
            "Modelo Whisper não encontrado. Baixe-o em Configurações › Voz e transcrição.",
            "Whisper model not found. Download it in Settings › Voice & transcription.",
        )
        .to_string());
    }

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_wav = std::env::temp_dir().join(format!("vokia-whisper-{nonce}.wav"));
    fs::write(&temp_wav, &wav_bytes).map_err(|e| e.to_string())?;
    let _guard = TempWavGuard(temp_wav.clone());

    run_whisper_cli(app, &bin_path, &model_path, &temp_wav, &model_id, &language).await
}

pub async fn transcribe_file(
    app: &AppHandle,
    file_path: &Path,
    model_override: Option<&str>,
    language_override: Option<&str>,
) -> Result<TranscribeResult, String> {
    let bytes = fs::read(file_path).map_err(|e| e.to_string())?;
    let hint_ext = file_path.extension().and_then(|e| e.to_str());
    transcribe_audio_bytes(app, &bytes, hint_ext, model_override, language_override).await
}

async fn run_whisper_cli(
    app: &AppHandle,
    bin_path: &Path,
    model_path: &Path,
    wav_path: &Path,
    model_id: &str,
    language: &str,
) -> Result<TranscribeResult, String> {
    let locale = locale_from_app(app);
    let started = Instant::now();
    let resolved = resolve_direct_executable(bin_path);
    let mut cmd = Command::new(&resolved.program);
    if !resolved.prefix_args.is_empty() {
        cmd.args(&resolved.prefix_args);
    }
    cmd.args(build_whisper_args(model_path, wav_path, language));
    if let Some(parent) = bin_path.parent() {
        cmd.current_dir(parent);
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().await.map_err(|e| {
        format!(
            "{}: {e}",
            tr(
                locale,
                "Falha ao executar whisper-cli",
                "Failed to run whisper-cli",
            )
        )
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            tr(
                locale,
                "Erro ao transcrever áudio com Whisper.",
                "Error transcribing audio with Whisper.",
            )
            .to_string()
        } else {
            stderr
        });
    }

    let raw_text = String::from_utf8_lossy(&output.stdout);
    let text = clean_whisper_transcript(&raw_text);

    Ok(TranscribeResult {
        text,
        duration_ms: started.elapsed().as_millis() as u64,
        model: model_id.to_string(),
        language: language.to_string(),
    })
}

fn clean_whisper_transcript(raw: &str) -> String {
    const ARTIFACTS: [&str; 6] = [
        "[BLANK_AUDIO]",
        "(blank audio)",
        "[SILENCE]",
        "(silence)",
        "[NO_SPEECH]",
        "[INAUDIBLE]",
    ];
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let mut cleaned = line.to_string();
            for marker in ARTIFACTS {
                let needle = marker.to_ascii_lowercase();
                while let Some(pos) = cleaned.to_ascii_lowercase().find(&needle) {
                    let end = pos + marker.len();
                    cleaned.replace_range(pos..end, " ");
                }
            }
            cleaned
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_catalog_contains_base_and_tiny() {
        assert!(find_model_spec("tiny").is_some());
        assert!(find_model_spec("base").is_some());
        assert!(find_model_spec("small").is_some());
        assert!(find_model_spec("nonexistent").is_none());
    }

    #[test]
    fn validate_wav_checks_header_and_length() {
        assert!(!is_wav_16k_mono_pcm16(&[0u8; 10]));
        let wav = encode_wav_pcm16(&[0.0, 0.5, -0.5], 16_000);
        assert!(is_wav_16k_mono_pcm16(&wav));
        let stereo_or_48k = encode_wav_pcm16(&[0.0, 0.5, -0.5], 48_000);
        assert!(!is_wav_16k_mono_pcm16(&stereo_or_48k));
    }

    #[test]
    fn symphonia_decodes_and_resamples_48k_wav_to_16k() {
        let wav_48k = encode_wav_pcm16(&vec![0.25; 480], 48_000);
        let converted = decode_with_symphonia_to_wav16k(&wav_48k, Some("wav")).unwrap();
        assert!(is_wav_16k_mono_pcm16(&converted));
    }

    #[test]
    fn build_whisper_args_includes_model_wav_and_language() {
        let args = build_whisper_args(Path::new("m.bin"), Path::new("a.wav"), "pt");
        assert!(args.contains(&"-m".to_string()));
        assert!(args.contains(&"m.bin".to_string()));
        assert!(args.contains(&"-f".to_string()));
        assert!(args.contains(&"a.wav".to_string()));
        assert!(args.contains(&"-l".to_string()));
        assert!(args.contains(&"pt".to_string()));
        assert!(args.contains(&"-nt".to_string()));
    }

    #[test]
    fn clean_whisper_transcript_strips_blank_audio() {
        assert_eq!(
            clean_whisper_transcript("Alô, tá me ouvindo? [BLANK_AUDIO]\n"),
            "Alô, tá me ouvindo?"
        );
        assert_eq!(clean_whisper_transcript("  [BLANK_AUDIO]  [SILENCE] "), "");
    }
}
