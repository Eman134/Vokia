use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{DbState, SETTING_WHISPER_CONFIG};
use crate::i18n::Locale;

const DEFAULT_MODEL_ID: &str = "base";
/// Acompanha o idioma do Vokia, resolvido a cada transcrição.
const APP_LANGUAGE: &str = "app";
const DEFAULT_LANGUAGE: &str = APP_LANGUAGE;
const VALID_LANGUAGES: &[&str] = &[APP_LANGUAGE, "auto", "pt", "en", "es"];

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

/// Quanto a chamada de voz espera antes de enviar o que ouviu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CallIntent {
    Direct,
    #[default]
    Balanced,
    Careful,
}

/// Motor usado para transcrever áudio e voz no Vokia.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TranscriptionEngine {
    #[default]
    Whisper,
    Hex,
    OpenaiCompatible,
    Deepgram,
    CustomCli,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WhisperConfig {
    pub engine: TranscriptionEngine,
    pub model: String,
    pub language: String,
    pub live_preview: bool,
    /// Id do dispositivo no WebView; vazio usa o padrão do sistema.
    pub microphone_id: String,
    pub call_intent: CallIntent,
    /// Caminho opcional do executável do Hex; vazio usa `hex` no PATH.
    pub hex_path: String,
    /// Comando externo com `{file}` (e opcional `{language}`).
    pub custom_cli_command: String,
    /// Base URL compatível com OpenAI (`/v1` ou `/v1/audio/transcriptions`).
    pub api_url: String,
    pub api_model: String,
    pub api_key: String,
    pub deepgram_api_key: String,
    pub deepgram_model: String,
}

impl Default for WhisperConfig {
    fn default() -> Self {
        Self {
            engine: TranscriptionEngine::default(),
            model: DEFAULT_MODEL_ID.to_string(),
            language: DEFAULT_LANGUAGE.to_string(),
            live_preview: true,
            microphone_id: String::new(),
            call_intent: CallIntent::default(),
            hex_path: String::new(),
            custom_cli_command: String::new(),
            api_url: "https://api.openai.com/v1".to_string(),
            api_model: "whisper-1".to_string(),
            api_key: String::new(),
            deepgram_api_key: String::new(),
            deepgram_model: "nova-3".to_string(),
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

pub fn app_whisper_language(locale: Locale) -> &'static str {
    let tag = locale.tag();
    tag.split_once('-').map_or(tag, |(language, _region)| language)
}

/// Idioma que vai para o whisper-cli, que não conhece a opção `app`.
pub fn resolve_language(language: &str, locale: Locale) -> &str {
    if language == APP_LANGUAGE {
        app_whisper_language(locale)
    } else {
        language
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
