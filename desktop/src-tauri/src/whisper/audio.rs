use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tauri::AppHandle;
use tokio::process::Command;

use crate::i18n::{self, locale_from_app};
use crate::silent_process::resolve_direct_executable;

#[cfg(windows)]
use crate::silent_process::CREATE_NO_WINDOW;

pub fn is_wav_16k_mono_pcm16(bytes: &[u8]) -> bool {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return false;
    }
    if &bytes[12..16] != b"fmt " {
        return false;
    }
    let audio_format = u16::from_le_bytes([bytes[20], bytes[21]]);
    let channels = u16::from_le_bytes([bytes[22], bytes[23]]);
    let sample_rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let bits_per_sample = u16::from_le_bytes([bytes[34], bytes[35]]);
    audio_format == 1 && channels == 1 && sample_rate == 16_000 && bits_per_sample == 16
}

pub fn encode_wav_pcm16(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let int16 = if clamped < 0.0 {
            (clamped * 32768.0).round() as i16
        } else {
            (clamped * 32767.0).round() as i16
        };
        out.extend_from_slice(&int16.to_le_bytes());
    }
    out
}

fn downsample_to_16k(samples: &[f32], input_rate: u32) -> Vec<f32> {
    if input_rate == 16_000 || samples.is_empty() {
        return samples.to_vec();
    }
    let ratio = input_rate as f64 / 16_000.0;
    let out_len = ((samples.len() as f64 / ratio).round() as usize).max(1);
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let start = (i as f64 * ratio).floor() as usize;
        let end = (((i + 1) as f64 * ratio).floor() as usize).min(samples.len());
        if end <= start {
            out.push(samples[start.min(samples.len() - 1)]);
        } else {
            let sum: f32 = samples[start..end].iter().sum();
            out.push(sum / (end - start) as f32);
        }
    }
    out
}

fn append_mono_f32(decoded: &AudioBufferRef<'_>, out: &mut Vec<f32>) {
    let frames = decoded.frames();
    let channels = decoded.spec().channels.count().max(1);
    let inv = 1.0 / channels as f32;
    let start = out.len();
    out.resize(start + frames, 0.0);

    match decoded {
        AudioBufferRef::F32(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += s * inv;
                }
            }
        }
        AudioBufferRef::S16(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += (s as f32 / 32768.0) * inv;
                }
            }
        }
        AudioBufferRef::S32(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += (s as f32 / 2_147_483_648.0) * inv;
                }
            }
        }
        AudioBufferRef::U8(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += ((s as f32 - 128.0) / 128.0) * inv;
                }
            }
        }
        AudioBufferRef::S24(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += (s.inner() as f32 / 8_388_608.0) * inv;
                }
            }
        }
        AudioBufferRef::F64(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += (s as f32) * inv;
                }
            }
        }
        AudioBufferRef::U16(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += ((s as f32 - 32768.0) / 32768.0) * inv;
                }
            }
        }
        AudioBufferRef::U24(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += ((s.inner() as f32 - 8_388_608.0) / 8_388_608.0) * inv;
                }
            }
        }
        AudioBufferRef::U32(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += ((s as f32 - 2_147_483_648.0) / 2_147_483_648.0) * inv;
                }
            }
        }
        AudioBufferRef::S8(buf) => {
            for ch in 0..channels {
                let plane = buf.chan(ch);
                for (i, &s) in plane.iter().enumerate() {
                    out[start + i] += (s as f32 / 128.0) * inv;
                }
            }
        }
    }
}

pub fn decode_with_symphonia_to_wav16k(
    bytes: &[u8],
    hint_ext: Option<&str>,
) -> Result<Vec<u8>, String> {
    let cursor = Cursor::new(bytes.to_vec());
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = hint_ext {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| e.to_string())?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "no_audio_track".to_string())?;
    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(16_000);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| e.to_string())?;

    let mut mono = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(pkt) => pkt,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(err) => return Err(err.to_string()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => append_mono_f32(&decoded, &mut mono),
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => return Err(err.to_string()),
        }
    }

    if mono.is_empty() {
        return Err("empty_decoded_audio".to_string());
    }
    let resampled = downsample_to_16k(&mono, sample_rate);
    Ok(encode_wav_pcm16(&resampled, 16_000))
}

async fn transcode_with_ffmpeg_to_wav16k(
    bytes: &[u8],
    hint_ext: Option<&str>,
) -> Result<Vec<u8>, String> {
    let ffmpeg = which::which("ffmpeg").map_err(|_| "ffmpeg_not_found".to_string())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let ext = hint_ext.unwrap_or("audio");
    let in_path = std::env::temp_dir().join(format!("vokia-in-{nonce}.{ext}"));
    let out_path = std::env::temp_dir().join(format!("vokia-out-{nonce}.wav"));
    fs::write(&in_path, bytes).map_err(|e| e.to_string())?;
    let _in_guard = TempWavGuard(in_path.clone());
    let _out_guard = TempWavGuard(out_path.clone());

    let resolved = resolve_direct_executable(&ffmpeg);
    let mut cmd = Command::new(&resolved.program);
    if !resolved.prefix_args.is_empty() {
        cmd.args(&resolved.prefix_args);
    }
    cmd.args([
        "-y",
        "-i",
        &in_path.to_string_lossy(),
        "-ar",
        "16000",
        "-ac",
        "1",
        "-c:a",
        "pcm_s16le",
        &out_path.to_string_lossy(),
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().await.map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    fs::read(&out_path).map_err(|e| e.to_string())
}

pub async fn ensure_wav_16k_mono(
    app: &AppHandle,
    bytes: &[u8],
    hint_ext: Option<&str>,
) -> Result<Vec<u8>, String> {
    if is_wav_16k_mono_pcm16(bytes) {
        return Ok(bytes.to_vec());
    }
    if let Ok(wav) = decode_with_symphonia_to_wav16k(bytes, hint_ext) {
        return Ok(wav);
    }
    if let Ok(wav) = transcode_with_ffmpeg_to_wav16k(bytes, hint_ext).await {
        return Ok(wav);
    }
    let locale = locale_from_app(app);
    Err(i18n::text(locale, "whisper.unsupportedAudio").to_string())
}

pub(super) struct TempWavGuard(pub(super) PathBuf);

impl Drop for TempWavGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
