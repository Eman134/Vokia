use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::query::{
    truncate_chars, MAX_WEB_SEARCH_RESPONSE_CHARS, MAX_WEB_SEARCH_SOURCES,
    MAX_WEB_SEARCH_SUMMARY_CHARS,
};

const SOURCE_TITLE_MAX_CHARS: usize = 140;
const SOURCE_SNIPPET_MAX_CHARS: usize = 280;
const MIN_SUMMARY_CHARS_AFTER_TRIM: usize = 200;
const MIN_URL_LEN: usize = 10;
const CAPTCHA_MARKERS: [&str; 6] = [
    "captcha",
    "verify you are human",
    "verifique que você é humano",
    "cloudflare turnstile",
    "recaptcha",
    "hcaptcha",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebSearchSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebSearchResponse {
    pub query: String,
    pub summary: String,
    pub sources: Vec<WebSearchSource>,
    pub backend: String,
    pub step_label: String,
    pub truncated: bool,
}

pub fn contains_captcha_marker(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    CAPTCHA_MARKERS.iter().any(|marker| lower.contains(marker))
}

fn trimmed_field<'a>(item: &'a Value, key: &str) -> Option<&'a str> {
    item.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn sources_from_json(parsed: &Value) -> Vec<WebSearchSource> {
    let mut sources = Vec::new();
    let mut seen_urls = HashSet::new();
    let items = parsed
        .get("sources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    for item in items {
        let url = item
            .get("url")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if !is_valid_http_url(url) || !seen_urls.insert(url.to_string()) {
            continue;
        }
        sources.push(WebSearchSource {
            title: trimmed_field(item, "title").map(|s| truncate_chars(s, SOURCE_TITLE_MAX_CHARS)),
            url: url.to_string(),
            snippet: trimmed_field(item, "snippet")
                .map(|s| truncate_chars(s, SOURCE_SNIPPET_MAX_CHARS)),
        });
        if sources.len() >= MAX_WEB_SEARCH_SOURCES {
            break;
        }
    }
    sources
}

pub fn parse_search_response(
    query: &str,
    raw: &str,
    backend: &str,
    step_label: &str,
) -> WebSearchResponse {
    let parsed =
        extract_json_object(raw).and_then(|slice| serde_json::from_str::<Value>(slice).ok());
    let Some(parsed) = parsed else {
        return finalize_response(
            query,
            raw.trim(),
            extract_urls_from_text(raw),
            backend,
            step_label,
        );
    };
    let summary = parsed
        .get("summary")
        .and_then(Value::as_str)
        .unwrap_or(raw)
        .trim();
    let mut sources = sources_from_json(&parsed);
    if sources.is_empty() {
        sources = extract_urls_from_text(raw);
    }
    finalize_response(query, summary, sources, backend, step_label)
}

fn response_chars(summary: &str, sources: &[WebSearchSource]) -> usize {
    let source_chars: usize = sources
        .iter()
        .map(|s| {
            s.url.chars().count()
                + s.title.as_ref().map_or(0, |t| t.chars().count())
                + s.snippet.as_ref().map_or(0, |sn| sn.chars().count())
        })
        .sum();
    summary.chars().count() + source_chars
}

fn finalize_response(
    query: &str,
    summary_raw: &str,
    sources: Vec<WebSearchSource>,
    backend: &str,
    step_label: &str,
) -> WebSearchResponse {
    let mut truncated = summary_raw.chars().count() > MAX_WEB_SEARCH_SUMMARY_CHARS;
    let mut summary = truncate_chars(summary_raw, MAX_WEB_SEARCH_SUMMARY_CHARS);
    let total_chars = response_chars(&summary, &sources);
    if total_chars > MAX_WEB_SEARCH_RESPONSE_CHARS {
        let excess = total_chars - MAX_WEB_SEARCH_RESPONSE_CHARS;
        let target = summary.chars().count().saturating_sub(excess);
        summary = truncate_chars(&summary, target.max(MIN_SUMMARY_CHARS_AFTER_TRIM));
        truncated = true;
    }
    WebSearchResponse {
        query: query.to_string(),
        summary,
        sources,
        backend: backend.to_string(),
        step_label: step_label.to_string(),
        truncated,
    }
}

fn extract_json_object(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    (end > start).then_some(&text[start..=end])
}

fn is_valid_http_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://")) && url.len() > MIN_URL_LEN
}

fn extract_urls_from_text(text: &str) -> Vec<WebSearchSource> {
    let mut sources = Vec::new();
    let mut seen = HashSet::new();
    for token in text.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| {
            matches!(
                c,
                '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\'' | ',' | '.' | ';'
            )
        });
        if is_valid_http_url(cleaned) && seen.insert(cleaned.to_string()) {
            sources.push(WebSearchSource {
                title: None,
                url: cleaned.to_string(),
                snippet: None,
            });
            if sources.len() >= MAX_WEB_SEARCH_SOURCES {
                break;
            }
        }
    }
    sources
}
