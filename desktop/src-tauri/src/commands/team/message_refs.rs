use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{self, locale_from_app, Locale};

const MAX_MESSAGE_REFS: usize = 5;
const REFERENCED_PREVIEW_CHARS: usize = 1200;
const REF_PREFIX: &str = "msg-";
// Formato curto copiado pela interface (messageRef.ts): a hora em base 36, sempre com oito caracteres.
const SHORT_REF_RADIX: u32 = 36;
const SHORT_REF_CHARS: usize = 8;

pub(crate) fn parse_message_ref(token: &str) -> Option<(i64, Option<i64>)> {
    let trimmed = token.trim().trim_start_matches('#');
    let rest = trimmed.strip_prefix(REF_PREFIX)?;
    if rest.len() == SHORT_REF_CHARS && !rest.contains('-') {
        let time = i64::from_str_radix(rest, SHORT_REF_RADIX).ok()?;
        return Some((time, None));
    }
    if let Some((time_str, id_str)) = rest.split_once('-') {
        let time = time_str.parse::<i64>().ok()?;
        let id = id_str.parse::<i64>().ok()?;
        Some((time, Some(id)))
    } else {
        let time = rest.parse::<i64>().ok()?;
        Some((time, None))
    }
}

fn extract_message_refs(text: &str) -> Vec<(String, i64, Option<i64>)> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find(REF_PREFIX) {
        let after_prefix = &rest[pos + REF_PREFIX.len()..];
        let ref_len = after_prefix
            .bytes()
            .take_while(|b| b.is_ascii_digit() || b.is_ascii_lowercase() || *b == b'-')
            .count();
        let candidate = &rest[pos..pos + REF_PREFIX.len() + ref_len];
        let trimmed = candidate.trim_end_matches('-');
        if let Some((time, id)) = parse_message_ref(trimmed) {
            if !found.iter().any(|(raw, _, _)| raw == trimmed) {
                found.push((trimmed.to_string(), time, id));
                if found.len() >= MAX_MESSAGE_REFS {
                    break;
                }
            }
        }
        rest = &rest[pos + REF_PREFIX.len() + ref_len..];
    }
    found
}

fn referenced_block(
    locale: Locale,
    label: &str,
    from: &str,
    to: &str,
    time: i64,
    text: &str,
) -> String {
    let preview: String = text.chars().take(REFERENCED_PREVIEW_CHARS).collect();
    i18n::format(
        locale,
        "commands.team.referencedMessage",
        &[
            ("label", label),
            ("from", from),
            ("to", to),
            ("time", &time.to_string()),
            ("text", &preview),
        ],
    )
}

pub(super) fn append_referenced_messages(app: &AppHandle, project_id: i64, text: String) -> String {
    let refs = extract_message_refs(&text);
    if refs.is_empty() {
        return text;
    }
    let state = app.state::<DbState>();
    let Ok(db) = state.require() else {
        return text;
    };
    let locale = locale_from_app(app);
    let blocks: Vec<String> = refs
        .into_iter()
        .filter_map(|(label, time, id)| {
            let msg = db
                .find_message_by_ref(project_id, time, id)
                .inspect_err(|error| crate::diagnostics::log_warn!("[message_refs] falha ao buscar {label}: {error}"))
                .ok()
                .flatten()?;
            Some(referenced_block(
                locale, &label, &msg.from, &msg.to, msg.time, &msg.text,
            ))
        })
        .collect();
    if blocks.is_empty() {
        return text;
    }
    format!("{text}\n\n{}", blocks.join("\n\n"))
}

#[cfg(test)]
#[path = "../../../tests/message_refs_tests.rs"]
mod message_ref_tests;
