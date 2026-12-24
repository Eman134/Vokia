use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reqwest::multipart::{Form, Part};
use serde_json::Value;
use tokio::process::Command;

use crate::silent_process::resolve_direct_executable;

#[cfg(windows)]
use crate::silent_process::CREATE_NO_WINDOW;

use super::config::{TranscriptionEngine, WhisperConfig};
use super::transcribe::{clean_whisper_transcript, TranscribeResult};

const API_TIMEOUT: Duration = Duration::from_secs(60);

pub fn detect_hex_binary(configured_path: &str) -> Option<PathBuf> {
    let trimmed = configured_path.trim();
    if !trimmed.is_empty() {
        let candidate = PathBuf::from(trimmed);
        if candidate.is_file() {
            return Some(candidate);
        }
        return which::which(trimmed).ok();
    }
    which::which("hex").ok()
}

pub fn engine_is_ready(cfg: &WhisperConfig, whisper_ready: bool, hex_installed: bool) -> bool {
    match cfg.engine {
        TranscriptionEngine::Whisper => whisper_ready,
        TranscriptionEngine::Hex => hex_installed,
        TranscriptionEngine::CustomCli => !cfg.custom_cli_command.trim().is_empty(),
        TranscriptionEngine::OpenaiCompatible => !cfg.api_url.trim().is_empty(),
        TranscriptionEngine::Deepgram => !cfg.deepgram_api_key.trim().is_empty(),
    }
}

pub async fn transcribe_with_hex(
    cfg: &WhisperConfig,
    wav_path: &Path,
    language: &str,
) -> Result<TranscribeResult, String> {
    let bin = detect_hex_binary(&cfg.hex_path).ok_or_else(|| {
        "Hex CLI not found. Install Hex (anoma.ly/hex) or set its path in Settings.".to_string()
    })?;
    let started = Instant::now();
    let resolved = resolve_direct_executable(&bin);
    let mut cmd = Command::new(&resolved.program);
    if !resolved.prefix_args.is_empty() {
        cmd.args(&resolved.prefix_args);
    }
    cmd.arg("transcribe").arg(wav_path);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("Failed to run Hex CLI: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Err(if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            "Hex CLI failed to transcribe audio.".to_string()
        });
    }

    let raw_text = String::from_utf8_lossy(&output.stdout);
    Ok(TranscribeResult {
        text: clean_whisper_transcript(&raw_text),
        duration_ms: started.elapsed().as_millis() as u64,
        model: "hex".to_string(),
        language: language.to_string(),
    })
}

pub fn split_command_args(command_line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut chars = command_line.chars().peekable();

    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == '\\' && q == '"' && matches!(chars.peek(), Some('"' | '\\')) {
                if let Some(escaped) = chars.next() {
                    current.push(escaped);
                }
            } else if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            c if c.is_whitespace() => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            other => current.push(other),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

pub fn build_custom_cli_invocation(
    template: &str,
    wav_path: &Path,
    language: &str,
) -> Result<(String, Vec<String>), String> {
    let tokens = split_command_args(template.trim());
    let Some((program, raw_args)) = tokens.split_first() else {
        return Err("Custom transcription command is empty.".to_string());
    };
    let wav_str = wav_path.to_string_lossy();
    let mut replaced_file = false;
    let mut args: Vec<String> = raw_args
        .iter()
        .map(|arg| {
            let mut next = arg.clone();
            if next.contains("{file}") {
                next = next.replace("{file}", &wav_str);
                replaced_file = true;
            }
            if next.contains("{language}") {
                next = next.replace("{language}", language);
            }
            next
        })
        .collect();
    if !replaced_file {
        args.push(wav_str.into_owned());
    }
    Ok((program.clone(), args))
}

pub async fn transcribe_with_custom_cli(
    cfg: &WhisperConfig,
    wav_path: &Path,
    language: &str,
) -> Result<TranscribeResult, String> {
    let (program, args) = build_custom_cli_invocation(&cfg.custom_cli_command, wav_path, language)?;
    let started = Instant::now();
    let bin = which::which(&program).unwrap_or_else(|_| PathBuf::from(&program));
    let resolved = resolve_direct_executable(&bin);
    let mut cmd = Command::new(&resolved.program);
    if !resolved.prefix_args.is_empty() {
        cmd.args(&resolved.prefix_args);
    }
    cmd.args(&args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("Failed to run custom transcription command `{program}`: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Custom transcription command `{program}` exited with an error.")
        } else {
            stderr
        });
    }

    let raw_text = String::from_utf8_lossy(&output.stdout);
    Ok(TranscribeResult {
        text: clean_whisper_transcript(&raw_text),
        duration_ms: started.elapsed().as_millis() as u64,
        model: program,
        language: language.to_string(),
    })
}

pub fn normalize_transcriptions_url(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/audio/transcriptions") {
        trimmed.to_string()
    } else if trimmed.ends_with("/v1") {
        format!("{trimmed}/audio/transcriptions")
    } else {
        format!("{trimmed}/v1/audio/transcriptions")
    }
}

pub async fn transcribe_with_openai_api(
    cfg: &WhisperConfig,
    wav_bytes: &[u8],
    language: &str,
) -> Result<TranscribeResult, String> {
    let url = cfg.api_url.trim();
    if url.is_empty() {
        return Err("Transcription API URL is empty.".to_string());
    }
    let endpoint = normalize_transcriptions_url(url);
    let model = if cfg.api_model.trim().is_empty() {
        "whisper-1".to_string()
    } else {
        cfg.api_model.trim().to_string()
    };

    crate::tls::install_crypto_provider();
    let client = reqwest::Client::builder()
        .timeout(API_TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;

    let file_part = Part::bytes(wav_bytes.to_vec())
        .file_name("audio.wav")
        .mime_str("audio/wav")
        .map_err(|e| e.to_string())?;
    let mut form = Form::new()
        .part("file", file_part)
        .text("model", model.clone());
    if language != "auto" && !language.trim().is_empty() {
        form = form.text("language", language.to_string());
    }

    let started = Instant::now();
    let mut req = client.post(&endpoint).multipart(form);
    if !cfg.api_key.trim().is_empty() {
        req = req.bearer_auth(cfg.api_key.trim());
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Failed to reach transcription API: {e}"))?;
    let status = resp.status();
    let body = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("Transcription API error ({status}): {body}"));
    }

    let text = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|v| v.get("text").and_then(Value::as_str).map(str::to_string))
        .unwrap_or(body);

    Ok(TranscribeResult {
        text: clean_whisper_transcript(&text),
        duration_ms: started.elapsed().as_millis() as u64,
        model,
        language: language.to_string(),
    })
}

pub fn build_deepgram_url(model: &str, language: &str) -> String {
    let model_name = if model.trim().is_empty() {
        "nova-3"
    } else {
        model.trim()
    };
    let mut url = format!("https://api.deepgram.com/v1/listen?model={model_name}&smart_format=true");
    let lang = language.trim();
    if lang == "auto" {
        url.push_str("&detect_language=true");
    } else if !lang.is_empty() {
        url.push_str("&language=");
        url.push_str(lang);
    }
    url
}

pub fn parse_deepgram_transcript(body: &str) -> Option<String> {
    let json: Value = serde_json::from_str(body).ok()?;
    json.pointer("/results/channels/0/alternatives/0/transcript")
        .and_then(Value::as_str)
        .map(str::to_string)
}

pub async fn transcribe_with_deepgram(
    cfg: &WhisperConfig,
    wav_bytes: &[u8],
    language: &str,
) -> Result<TranscribeResult, String> {
    let api_key = cfg.deepgram_api_key.trim();
    if api_key.is_empty() {
        return Err("Deepgram API key is empty.".to_string());
    }
    let model = if cfg.deepgram_model.trim().is_empty() {
        "nova-3".to_string()
    } else {
        cfg.deepgram_model.trim().to_string()
    };
    let endpoint = build_deepgram_url(&model, language);

    crate::tls::install_crypto_provider();
    let client = reqwest::Client::builder()
        .timeout(API_TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;

    let started = Instant::now();
    let resp = client
        .post(&endpoint)
        .header("Authorization", format!("Token {api_key}"))
        .header("Content-Type", "audio/wav")
        .body(wav_bytes.to_vec())
        .send()
        .await
        .map_err(|e| format!("Failed to reach Deepgram API: {e}"))?;
    let status = resp.status();
    let body = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("Deepgram API error ({status}): {body}"));
    }

    let text = parse_deepgram_transcript(&body).unwrap_or_default();
    Ok(TranscribeResult {
        text: clean_whisper_transcript(&text),
        duration_ms: started.elapsed().as_millis() as u64,
        model,
        language: language.to_string(),
    })
}
