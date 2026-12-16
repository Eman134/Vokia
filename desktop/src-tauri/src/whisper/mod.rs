mod audio;
mod config;
mod install;
mod paths;
mod transcribe;

#[cfg(test)]
mod tests;

pub use install::{delete_model, download_model, status, WhisperStatus};
pub use transcribe::{transcribe_audio_bytes, transcribe_file, TranscribeResult};
