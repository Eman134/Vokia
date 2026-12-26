use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use reqwest::multipart::{Form, Part};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use crate::silent_process::resolve_direct_executable;

#[cfg(windows)]
use crate::silent_process::CREATE_NO_WINDOW;

use super::transcribe::{clean_whisper_transcript, TranscribeResult};

const START_TIMEOUT: Duration = Duration::from_secs(12);
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const INFERENCE_TIMEOUT: Duration = Duration::from_secs(45);

struct RunningServer {
    model_path: PathBuf,
    port: u16,
    child: Child,
}

impl RunningServer {
    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}

fn server_slot() -> &'static Mutex<Option<RunningServer>> {
    static SLOT: OnceLock<Mutex<Option<RunningServer>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn pick_free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener.local_addr().map(|addr| addr.port()).map_err(|e| e.to_string())
}

pub(super) fn build_whisper_server_args(model_path: &Path, port: u16) -> Vec<String> {
    vec![
        "--model".to_string(),
        model_path.to_string_lossy().into_owned(),
        "--host".to_string(),
        "127.0.0.1".to_string(),
        "--port".to_string(),
        port.to_string(),
        "--inference-path".to_string(),
        "/inference".to_string(),
    ]
}

async fn ensure_server_port(server_bin: &Path, model_path: &Path) -> Result<u16, String> {
    let mut guard = server_slot().lock().await;
    if let Some(running) = guard.as_mut() {
        if running.model_path == model_path && running.is_alive() {
            return Ok(running.port);
        }
    }
    // Drop anterior (encerra processo antigo) antes de subir outro modelo.
    *guard = None;

    let port = pick_free_port()?;
    let resolved = resolve_direct_executable(server_bin);
    let mut cmd = Command::new(&resolved.program);
    if !resolved.prefix_args.is_empty() {
        cmd.args(&resolved.prefix_args);
    }
    cmd.args(build_whisper_server_args(model_path, port));
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(parent) = server_bin.parent() {
        cmd.current_dir(parent);
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start whisper-server: {e}"))?;

    let deadline = Instant::now() + START_TIMEOUT;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("whisper-server exited early with status {status}"));
        }
        if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.start_kill();
            return Err("Timed out waiting for whisper-server to start.".to_string());
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }

    *guard = Some(RunningServer {
        model_path: model_path.to_path_buf(),
        port,
        child,
    });
    Ok(port)
}

pub(super) async fn try_transcribe_with_server(
    server_bin: &Path,
    model_path: &Path,
    model_id: &str,
    wav_bytes: &[u8],
    language: &str,
    prompt: Option<&str>,
) -> Result<TranscribeResult, String> {
    let started = Instant::now();
    let port = ensure_server_port(server_bin, model_path).await?;
    let endpoint = format!("http://127.0.0.1:{port}/inference");

    let client = reqwest::Client::builder()
        .timeout(INFERENCE_TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;
    let file_part = Part::bytes(wav_bytes.to_vec())
        .file_name("audio.wav")
        .mime_str("audio/wav")
        .map_err(|e| e.to_string())?;
    let mut form = Form::new()
        .part("file", file_part)
        .text("response_format", "json")
        .text("language", language.to_string());
    if let Some(p) = prompt.filter(|s| !s.trim().is_empty()) {
        form = form.text("prompt", p.to_string());
    }

    let resp = client
        .post(&endpoint)
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("whisper-server request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("whisper-server returned {status}: {body}"));
    }

    let text = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|v| v.get("text").and_then(Value::as_str).map(str::to_string))
        .unwrap_or(body);

    Ok(TranscribeResult {
        text: clean_whisper_transcript(&text),
        duration_ms: started.elapsed().as_millis() as u64,
        model: model_id.to_string(),
        language: language.to_string(),
    })
}
