use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::AppHandle;
use tokio::process::Command;

use crate::i18n::{self, locale_from_app};
use crate::silent_process::resolve_direct_executable;

#[cfg(windows)]
use crate::silent_process::CREATE_NO_WINDOW;

use super::audio::{ensure_wav_16k_mono, TempWavGuard};
use super::config::{
    find_model_spec, load_config, normalize_language, resolve_language, TranscriptionEngine,
};
use super::engines::{
    transcribe_with_custom_cli, transcribe_with_deepgram, transcribe_with_hex,
    transcribe_with_openai_api,
};
use super::paths::{locate_binary, locate_server_binary, model_file_path, whisper_root_dir};
use super::server::try_transcribe_with_server;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscribeResult {
    pub text: String,
    pub duration_ms: u64,
    pub model: String,
    pub language: String,
}

pub fn build_whisper_args(model_path: &Path, wav_path: &Path, language: &str) -> Vec<String> {
    build_whisper_args_with_prompt(model_path, wav_path, language, None)
}

pub fn build_whisper_args_with_prompt(
    model_path: &Path,
    wav_path: &Path,
    language: &str,
    prompt: Option<&str>,
) -> Vec<String> {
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
    if let Some(p) = prompt.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--prompt".to_string());
        args.push(p.to_string());
    }
    args
}

pub(super) fn build_domain_prompt(app: &AppHandle) -> Option<String> {
    use tauri::Manager;
    let mut names = vec!["Vokia".to_string()];
    if let Some(registry) = app.try_state::<crate::agents::AgentRegistry>() {
        if let Ok(team) = registry.team() {
            for profile in team.profiles().iter().take(12) {
                let name = profile.name.trim();
                if !name.is_empty() && !names.iter().any(|existing| existing == name) {
                    names.push(name.to_string());
                }
            }
        }
    }
    Some(names.join(", "))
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

    let cfg = load_config(app);
    let language = language_override
        .map(|l| normalize_language(Some(l)))
        .unwrap_or_else(|| cfg.language.clone());
    let language = resolve_language(&language, locale);

    if cfg.engine == TranscriptionEngine::OpenaiCompatible {
        return transcribe_with_openai_api(&cfg, &wav_bytes, language).await;
    }
    if cfg.engine == TranscriptionEngine::Deepgram {
        return transcribe_with_deepgram(&cfg, &wav_bytes, language).await;
    }

    let prompt = build_domain_prompt(app);

    if cfg.engine == TranscriptionEngine::Whisper {
        let root = whisper_root_dir(app)?;
        let model_id = model_override
            .filter(|id| find_model_spec(id).is_some())
            .unwrap_or(&cfg.model)
            .to_string();
        let model_path = model_file_path(&root, &model_id);
        if !model_path.is_file() {
            return Err(i18n::text(locale, "whisper.modelNotFound").to_string());
        }
        // Usa whisper-server residente quando disponível (modelo fica quente em RAM/VRAM);
        // se não existir ou falhar, cai de volta para whisper-cli automaticamente.
        if let Some(server_bin) = locate_server_binary(&root) {
            if let Ok(result) = try_transcribe_with_server(
                &server_bin,
                &model_path,
                &model_id,
                &wav_bytes,
                language,
                prompt.as_deref(),
            )
            .await
            {
                return Ok(result);
            }
        }
        let bin_path = locate_binary(&root)
            .ok_or_else(|| i18n::text(locale, "whisper.notInstalled").to_string())?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_wav = std::env::temp_dir().join(format!("vokia-whisper-{nonce}.wav"));
        tokio::fs::write(&temp_wav, &wav_bytes)
            .await
            .map_err(|e| e.to_string())?;
        let _guard = TempWavGuard(temp_wav.clone());
        return run_whisper_cli(
            app,
            &bin_path,
            &model_path,
            &temp_wav,
            &model_id,
            language,
            prompt.as_deref(),
        )
        .await;
    }

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_wav = std::env::temp_dir().join(format!("vokia-whisper-{nonce}.wav"));
    tokio::fs::write(&temp_wav, &wav_bytes)
        .await
        .map_err(|e| e.to_string())?;
    let _guard = TempWavGuard(temp_wav.clone());

    match cfg.engine {
        TranscriptionEngine::Hex => transcribe_with_hex(&cfg, &temp_wav, language).await,
        TranscriptionEngine::CustomCli => {
            transcribe_with_custom_cli(&cfg, &temp_wav, language).await
        }
        TranscriptionEngine::OpenaiCompatible
        | TranscriptionEngine::Deepgram
        | TranscriptionEngine::Whisper => unreachable!(),
    }
}

const MAX_AUDIO_FILE_BYTES: u64 = 50 * 1024 * 1024;

pub async fn transcribe_file(
    app: &AppHandle,
    file_path: &Path,
    model_override: Option<&str>,
    language_override: Option<&str>,
) -> Result<TranscribeResult, String> {
    let meta = tokio::fs::metadata(file_path)
        .await
        .map_err(|e| e.to_string())?;
    if meta.len() > MAX_AUDIO_FILE_BYTES {
        return Err("Audio file exceeds the 50 MB limit".to_string());
    }
    let bytes = tokio::fs::read(file_path)
        .await
        .map_err(|e| e.to_string())?;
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
    prompt: Option<&str>,
) -> Result<TranscribeResult, String> {
    let locale = locale_from_app(app);
    let started = Instant::now();
    let resolved = resolve_direct_executable(bin_path);
    let mut cmd = Command::new(&resolved.program);
    if !resolved.prefix_args.is_empty() {
        cmd.args(&resolved.prefix_args);
    }
    cmd.args(build_whisper_args_with_prompt(
        model_path, wav_path, language, prompt,
    ));
    if let Some(parent) = bin_path.parent() {
        cmd.current_dir(parent);
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().await.map_err(|e| {
        let err = e.to_string();
        i18n::format(locale, "whisper.runFailed", &[("error", &err)])
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            i18n::text(locale, "whisper.transcribeFailed").to_string()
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

pub(super) fn clean_whisper_transcript(raw: &str) -> String {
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
            cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
