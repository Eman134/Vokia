use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

const WHISPER_DIR: &str = "whisper";
const WHISPER_BIN_DIR: &str = "bin";
const WHISPER_MODELS_DIR: &str = "models";

#[cfg(windows)]
pub(super) const WHISPER_CLI_BIN_NAME: &str = "whisper-cli.exe";
#[cfg(not(windows))]
pub(super) const WHISPER_CLI_BIN_NAME: &str = "whisper-cli";

#[cfg(windows)]
pub(super) const WHISPER_SERVER_BIN_NAME: &str = "whisper-server.exe";
#[cfg(not(windows))]
pub(super) const WHISPER_SERVER_BIN_NAME: &str = "whisper-server";

pub(super) fn whisper_root_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join(WHISPER_DIR))
        .map_err(|error| error.to_string())
}

pub(super) fn bin_dir(root: &Path) -> PathBuf {
    root.join(WHISPER_BIN_DIR)
}

pub(super) fn models_dir(root: &Path) -> PathBuf {
    root.join(WHISPER_MODELS_DIR)
}

pub(super) fn model_file_path(root: &Path, model_id: &str) -> PathBuf {
    models_dir(root).join(format!("ggml-{model_id}.bin"))
}

pub(super) fn locate_binary(root: &Path) -> Option<PathBuf> {
    let local = bin_dir(root).join(WHISPER_CLI_BIN_NAME);
    if local.is_file() {
        return Some(local);
    }
    which::which("whisper-cli").ok()
}

pub(super) fn locate_server_binary(root: &Path) -> Option<PathBuf> {
    let local = bin_dir(root).join(WHISPER_SERVER_BIN_NAME);
    if local.is_file() {
        return Some(local);
    }
    which::which("whisper-server").ok()
}
