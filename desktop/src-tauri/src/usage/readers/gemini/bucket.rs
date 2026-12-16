use serde_json::Value as Json;

use super::super::parse_timestamp_secs;
use crate::usage::model::{UsageWindow, DAILY_MINS, FIVE_HOUR_MINS, WEEKLY_MINS};

const SIX_HOURS_SECS: u64 = 6 * 3_600;
const MIN_WINDOW_SECS: u64 = 60;
const DESCRIPTOR_FIELDS: [&str; 9] = [
    "bucketId",
    "id",
    "label",
    "name",
    "period",
    "window",
    "windowType",
    "quotaType",
    "displayName",
];
const WEEKLY_HINTS: [&str; 5] = ["week", "7d", "7 d", "seven", "semanal"];
const FIVE_HOUR_HINTS: [&str; 8] = [
    "5h",
    "5 h",
    "5-h",
    "five-hour",
    "five_hour",
    "five hour",
    "rolling",
    "short",
];
const DAILY_HINTS: [&str; 3] = ["daily", "24h", "1d"];

pub(super) fn parse_gemini_bucket(bucket: &Json, now_ms: u64) -> Option<UsageWindow> {
    let resets_at = bucket
        .get("resetTime")
        .or_else(|| bucket.get("reset_time"))
        .or_else(|| bucket.get("resetsAt"))
        .and_then(parse_timestamp_secs)
        .unwrap_or(0);

    let remaining_fraction = bucket
        .get("remainingFraction")
        .or_else(|| bucket.get("remaining_fraction"))
        .and_then(Json::as_f64);

    let (percent, rejected) = match remaining_fraction {
        Some(fraction) if fraction.is_finite() => {
            let clamped = fraction.clamp(0.0, 1.0);
            let used = ((1.0 - clamped) * 100.0).round().clamp(0.0, 100.0) as u8;
            (used, clamped <= 0.0)
        }
        // Omitted remainingFraction with a valid resetTime means exhausted (0% remaining).
        None if resets_at > 0 => (100, true),
        _ => return None,
    };

    let duration_mins = classify_bucket_duration_mins(bucket, resets_at, now_ms);
    let mut window = UsageWindow::new(percent, resets_at, duration_mins);
    window.rejected = rejected;
    Some(window)
}

fn explicit_duration_mins(bucket: &Json) -> Option<u32> {
    let mins = bucket
        .get("windowDurationMins")
        .or_else(|| bucket.get("durationMins"))
        .and_then(Json::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n > 0);
    if mins.is_some() {
        return mins;
    }
    let secs = bucket
        .get("durationSeconds")
        .or_else(|| bucket.get("windowDurationSeconds"))
        .and_then(Json::as_u64)
        .filter(|&n| n >= MIN_WINDOW_SECS);
    if let Some(secs) = secs {
        return Some((secs / 60) as u32);
    }
    // `windowDuration` vem como texto no formato "604800s".
    let secs = bucket
        .get("windowDuration")
        .and_then(Json::as_str)
        .and_then(|raw| raw.trim().strip_suffix('s'))
        .and_then(|digits| digits.parse::<u64>().ok())
        .filter(|&n| n >= MIN_WINDOW_SECS)?;
    Some((secs / 60) as u32)
}

fn descriptor_duration_mins(bucket: &Json) -> Option<u32> {
    let mut descriptor = String::new();
    for text in DESCRIPTOR_FIELDS
        .iter()
        .filter_map(|field| bucket.get(*field).and_then(Json::as_str))
    {
        descriptor.push(' ');
        descriptor.push_str(&text.to_ascii_lowercase());
    }
    let has_any = |hints: &[&str]| hints.iter().any(|hint| descriptor.contains(hint));
    if has_any(&WEEKLY_HINTS) {
        Some(WEEKLY_MINS)
    } else if has_any(&FIVE_HOUR_HINTS) {
        Some(FIVE_HOUR_MINS)
    } else if has_any(&DAILY_HINTS) {
        Some(DAILY_MINS)
    } else {
        None
    }
}

fn classify_bucket_duration_mins(bucket: &Json, resets_at: u64, now_ms: u64) -> u32 {
    if let Some(mins) = explicit_duration_mins(bucket).or_else(|| descriptor_duration_mins(bucket))
    {
        return mins;
    }
    let now_secs = now_ms / 1_000;
    if resets_at > now_secs.saturating_add(SIX_HOURS_SECS) {
        WEEKLY_MINS
    } else {
        FIVE_HOUR_MINS
    }
}

pub(super) fn update_worst(target: &mut Option<UsageWindow>, candidate: &UsageWindow) {
    match target {
        Some(existing) if candidate.percent > existing.percent => *existing = candidate.clone(),
        None => *target = Some(candidate.clone()),
        _ => {}
    }
}
