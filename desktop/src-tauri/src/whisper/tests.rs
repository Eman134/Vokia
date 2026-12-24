use std::path::Path;

use crate::i18n::Locale;

use super::audio::{decode_with_symphonia_to_wav16k, encode_wav_pcm16, is_wav_16k_mono_pcm16};
use super::config::{find_model_spec, normalize_language, resolve_language, CallIntent, WhisperConfig};
use super::transcribe::{build_whisper_args, clean_whisper_transcript};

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
fn default_language_follows_the_app() {
    let language = WhisperConfig::default().language;
    assert_eq!(resolve_language(&language, Locale::PtBr), "pt");
    assert_eq!(resolve_language(&language, Locale::EnUs), "en");
}

#[test]
fn explicit_language_ignores_the_app() {
    for saved in ["auto", "pt", "en", "es"] {
        let language = normalize_language(Some(saved));
        assert_eq!(resolve_language(&language, Locale::EnUs), saved);
    }
}

#[test]
fn config_saved_before_new_fields_keeps_its_choices() {
    let saved = r#"{"model":"large-v3-turbo","language":"pt","livePreview":false}"#;
    let config: WhisperConfig = serde_json::from_str(saved).unwrap();
    assert_eq!(config.model, "large-v3-turbo");
    assert_eq!(config.language, "pt");
    assert!(!config.live_preview);
    assert_eq!(config.microphone_id, "");
    assert_eq!(config.call_intent, CallIntent::Balanced);
}

#[test]
fn clean_whisper_transcript_strips_blank_audio() {
    assert_eq!(
        clean_whisper_transcript("Alô, tá me ouvindo? [BLANK_AUDIO]\n"),
        "Alô, tá me ouvindo?"
    );
    assert_eq!(clean_whisper_transcript("  [BLANK_AUDIO]  [SILENCE] "), "");
}
