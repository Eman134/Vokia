use serde_json::Value as Json;

use super::super::UsageReadError;
use super::bucket::{parse_gemini_bucket, update_worst};
use crate::usage::model::{
    ProviderPlanUsage, ProviderUsageGroup, UsageWindow, FIVE_HOUR_MINS, WEEKLY_MINS,
};

const PROVIDER_ID: &str = "antigravity";
const PROVIDER_LABEL: &str = "Gemini";
const FALLBACK_GROUP_SLUG: &str = "gemini";

fn first_text<'a>(group: &'a Json, fields: &[&str]) -> Option<&'a str> {
    fields
        .iter()
        .find_map(|field| group.get(*field))
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn extract_group_models(group: &Json) -> Vec<String> {
    let mut models: Vec<String> = Vec::new();
    let items = group
        .get("models")
        .or_else(|| group.get("modelIds"))
        .and_then(Json::as_array);
    for item in items.into_iter().flatten() {
        let candidate = item
            .as_str()
            .or_else(|| item.get("modelId").and_then(Json::as_str))
            .or_else(|| item.get("id").and_then(Json::as_str))
            .or_else(|| item.get("name").and_then(Json::as_str));
        if let Some(name) = candidate.map(str::trim).filter(|s| !s.is_empty()) {
            if !models.iter().any(|existing| existing == name) {
                models.push(name.to_string());
            }
        }
    }
    models
}

fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() {
        FALLBACK_GROUP_SLUG.to_string()
    } else {
        trimmed.to_string()
    }
}

struct GroupHeader {
    id: String,
    display_name: String,
    models: Vec<String>,
    is_gemini: bool,
}

impl GroupHeader {
    fn of(group: &Json, index: usize) -> Self {
        let display_name = first_text(
            group,
            &["displayName", "name", "label", "groupName", "groupId", "id"],
        )
        .map(str::to_string)
        .unwrap_or_else(|| format!("Gemini Group {}", index + 1));
        let id = first_text(group, &["groupId", "id"])
            .map(str::to_string)
            .unwrap_or_else(|| slugify(&display_name));
        let models = extract_group_models(group);
        let is_gemini = display_name.to_ascii_lowercase().contains("gemini")
            || id.to_ascii_lowercase().contains("gemini")
            || models
                .iter()
                .any(|m| m.to_ascii_lowercase().contains("gemini"));
        Self {
            id,
            display_name,
            models,
            is_gemini,
        }
    }

    fn buckets<'a>(&self, group: &'a Json) -> Vec<&'a Json> {
        group
            .get("buckets")
            .or_else(|| group.get("quotaBuckets"))
            .or_else(|| group.get("windows"))
            .and_then(Json::as_array)
            .map(|arr| arr.iter().collect())
            .unwrap_or_else(|| vec![group])
    }
}

// Pior janela de 5h e semanal, no geral e só entre os grupos Gemini (estes têm prioridade).
#[derive(Default)]
struct WorstWindows {
    gemini_five_hour: Option<UsageWindow>,
    gemini_weekly: Option<UsageWindow>,
    any_five_hour: Option<UsageWindow>,
    any_weekly: Option<UsageWindow>,
}

impl WorstWindows {
    fn record(&mut self, window: &UsageWindow, is_gemini: bool) {
        let (any, gemini) = if window.duration_mins == FIVE_HOUR_MINS {
            (&mut self.any_five_hour, &mut self.gemini_five_hour)
        } else if window.duration_mins == WEEKLY_MINS {
            (&mut self.any_weekly, &mut self.gemini_weekly)
        } else {
            return;
        };
        update_worst(any, window);
        if is_gemini {
            update_worst(gemini, window);
        }
    }
}

fn window_suffix(window: &UsageWindow) -> &'static str {
    if window.duration_mins == FIVE_HOUR_MINS {
        "5h"
    } else if window.duration_mins == WEEKLY_MINS {
        "weekly"
    } else {
        "window"
    }
}

fn usage_groups_of(
    group: &Json,
    index: usize,
    now_ms: u64,
    worst: &mut WorstWindows,
) -> Vec<ProviderUsageGroup> {
    let header = GroupHeader::of(group, index);
    let buckets = header.buckets(group);
    let multi_bucket = buckets.len() > 1;
    let mut out = Vec::new();
    for (bucket_idx, bucket) in buckets.into_iter().enumerate() {
        let Some(window) = parse_gemini_bucket(bucket, now_ms) else {
            continue;
        };
        worst.record(&window, header.is_gemini);
        let (id, label) = if multi_bucket {
            (
                format!("{}:{}:{bucket_idx}", header.id, window_suffix(&window)),
                format!("{} ({})", header.display_name, window.kind.label()),
            )
        } else {
            (header.id.clone(), header.display_name.clone())
        };
        out.push(ProviderUsageGroup {
            id,
            label,
            models: header.models.clone(),
            window,
        });
    }
    out
}

/// Parses `retrieveUserQuotaSummary` response (`groups[]`) into `ProviderPlanUsage`.
/// Treats an omitted `remainingFraction` with a valid `resetTime` as exhausted (`0%` remaining / `100%` used).
pub fn parse_quota_summary_json(
    body: &str,
    now_ms: u64,
) -> Result<Option<ProviderPlanUsage>, UsageReadError> {
    let value: Json = serde_json::from_str(body).map_err(|err| {
        UsageReadError::new(format!(
            "Resposta JSON inválida de retrieveUserQuotaSummary: {err}"
        ))
    })?;
    let Some(raw_groups) = value
        .get("groups")
        .or_else(|| value.pointer("/command/data/groups"))
        .and_then(Json::as_array)
    else {
        return Ok(None);
    };

    let mut worst = WorstWindows::default();
    let groups: Vec<ProviderUsageGroup> = raw_groups
        .iter()
        .enumerate()
        .flat_map(|(index, group)| usage_groups_of(group, index, now_ms, &mut worst))
        .collect();
    if groups.is_empty() {
        return Ok(None);
    }

    Ok(Some(ProviderPlanUsage {
        provider_id: PROVIDER_ID.to_string(),
        label: Some(PROVIDER_LABEL.to_string()),
        primary: worst.gemini_five_hour.or(worst.any_five_hour),
        secondary: worst.gemini_weekly.or(worst.any_weekly),
        tertiary: None,
        groups,
        credits_available: None,
        reset_credits_available: None,
        updated_at_ms: now_ms,
        read_failed: false,
    }))
}
