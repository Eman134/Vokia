use std::path::Path;

use super::audio::{decode_with_symphonia_to_wav16k, encode_wav_pcm16, is_wav_16k_mono_pcm16};
use super::config::find_model_spec;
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
fn clean_whisper_transcript_strips_blank_audio() {
    assert_eq!(
        clean_whisper_transcript("Alô, tá me ouvindo? [BLANK_AUDIO]\n"),
        "Alô, tá me ouvindo?"
    );
    assert_eq!(clean_whisper_transcript("  [BLANK_AUDIO]  [SILENCE] "), "");
}
