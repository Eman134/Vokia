use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{DbState, SETTING_WHISPER_CONFIG};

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
