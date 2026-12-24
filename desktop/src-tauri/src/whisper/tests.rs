use std::path::Path;

use crate::i18n::Locale;

use super::audio::{decode_with_symphonia_to_wav16k, encode_wav_pcm16, is_wav_16k_mono_pcm16};
use super::config::{
    find_model_spec, normalize_language, resolve_language, CallIntent, TranscriptionEngine,
    WhisperConfig,
};
use super::engines::{
    build_custom_cli_invocation, build_deepgram_url, engine_is_ready, normalize_transcriptions_url,
    parse_deepgram_transcript, split_command_args,
};
use super::server::build_whisper_server_args;
use super::transcribe::{build_whisper_args, build_whisper_args_with_prompt, clean_whisper_transcript};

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

#[test]
fn config_defaults_to_whisper_engine_for_old_payloads() {
    let saved = r#"{"model":"base","language":"pt"}"#;
    let config: WhisperConfig = serde_json::from_str(saved).unwrap();
    assert_eq!(config.engine, TranscriptionEngine::Whisper);
    assert_eq!(config.hex_path, "");
    assert_eq!(config.custom_cli_command, "");
}

#[test]
fn split_command_args_handles_quotes_and_spaces() {
    assert_eq!(
        split_command_args(r#""C:\Program Files\stt\stt.exe" --lang pt "{file}""#),
        vec![r#"C:\Program Files\stt\stt.exe"#, "--lang", "pt", "{file}"]
    );
}

#[test]
fn build_custom_cli_invocation_replaces_placeholders_and_appends_file() {
    let (program, args) =
        build_custom_cli_invocation("my-stt -l {language} {file}", Path::new("/tmp/a.wav"), "pt")
            .unwrap();
    assert_eq!(program, "my-stt");
    assert_eq!(args, vec!["-l", "pt", "/tmp/a.wav"]);

    let (program2, args2) =
        build_custom_cli_invocation("hex transcribe", Path::new("/tmp/b.wav"), "en").unwrap();
    assert_eq!(program2, "hex");
    assert_eq!(args2, vec!["transcribe", "/tmp/b.wav"]);
}

#[test]
fn normalize_transcriptions_url_handles_common_shapes() {
    assert_eq!(
        normalize_transcriptions_url("https://api.openai.com/v1"),
        "https://api.openai.com/v1/audio/transcriptions"
    );
    assert_eq!(
        normalize_transcriptions_url("http://127.0.0.1:8000/"),
        "http://127.0.0.1:8000/v1/audio/transcriptions"
    );
    assert_eq!(
        normalize_transcriptions_url("http://localhost:8000/v1/audio/transcriptions"),
        "http://localhost:8000/v1/audio/transcriptions"
    );
}

#[test]
fn engine_is_ready_respects_selected_engine() {
    let mut cfg = WhisperConfig::default();
    assert!(!engine_is_ready(&cfg, false, true));
    assert!(engine_is_ready(&cfg, true, false));

    cfg.engine = TranscriptionEngine::Hex;
    assert!(!engine_is_ready(&cfg, true, false));
    assert!(engine_is_ready(&cfg, false, true));

    cfg.engine = TranscriptionEngine::CustomCli;
    assert!(!engine_is_ready(&cfg, true, true));
    cfg.custom_cli_command = "my-stt {file}".to_string();
    assert!(engine_is_ready(&cfg, false, false));

    cfg.engine = TranscriptionEngine::OpenaiCompatible;
    assert!(engine_is_ready(&cfg, false, false));
    cfg.api_url = "  ".to_string();
    assert!(!engine_is_ready(&cfg, true, true));

    cfg.engine = TranscriptionEngine::Deepgram;
    assert!(!engine_is_ready(&cfg, true, true));
    cfg.deepgram_api_key = "dg-key".to_string();
    assert!(engine_is_ready(&cfg, false, false));
}

#[test]
fn build_deepgram_url_handles_language_and_auto() {
    assert_eq!(
        build_deepgram_url("nova-3", "pt"),
        "https://api.deepgram.com/v1/listen?model=nova-3&smart_format=true&language=pt"
    );
    assert_eq!(
        build_deepgram_url("", "auto"),
        "https://api.deepgram.com/v1/listen?model=nova-3&smart_format=true&detect_language=true"
    );
}

#[test]
fn parse_deepgram_transcript_extracts_nested_text() {
    let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":"Olá mundo"}]}]}}"#;
    assert_eq!(parse_deepgram_transcript(body).as_deref(), Some("Olá mundo"));
    assert_eq!(parse_deepgram_transcript("{}"), None);
}

#[test]
fn build_whisper_args_includes_prompt_when_present() {
    let args = build_whisper_args_with_prompt(
        Path::new("m.bin"),
        Path::new("a.wav"),
        "pt",
        Some("Vokia, Argo, Lumen"),
    );
    assert!(args.contains(&"--prompt".to_string()));
    assert!(args.contains(&"Vokia, Argo, Lumen".to_string()));
}

#[test]
fn build_whisper_server_args_binds_loopback_and_inference_path() {
    let args = build_whisper_server_args(Path::new("m.bin"), 8123);
    assert!(args.contains(&"--model".to_string()));
    assert!(args.contains(&"m.bin".to_string()));
    assert!(args.contains(&"--host".to_string()));
    assert!(args.contains(&"127.0.0.1".to_string()));
    assert!(args.contains(&"--port".to_string()));
    assert!(args.contains(&"8123".to_string()));
    assert!(args.contains(&"/inference".to_string()));
}
