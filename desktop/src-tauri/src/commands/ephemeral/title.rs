use tauri::{AppHandle, Emitter};

use crate::attachments::ATTACHMENTS_HEADER;
use crate::db::Db;

use super::{EphemeralRoomRenamedEvent, EPHEMERAL_ROOM_RENAMED_EVENT};

const REQUEST_TITLE_MAX_CHARS: usize = 48;
const USER: &str = "user";

fn is_default_room_title(title: &str) -> bool {
    let lower = title.trim().to_lowercase();
    lower.is_empty()
        || lower == "new thread"
        || lower == "nova thread"
        || lower == "nova conversa"
        || lower == "new chat"
}

pub(crate) fn extract_thread_title(raw: &str) -> (Option<String>, String) {
    const OPEN: &str = "<thread_title>";
    const CLOSE: &str = "</thread_title>";
    if let Some(start) = raw.find(OPEN) {
        let after_open = start + OPEN.len();
        if let Some(rel_end) = raw[after_open..].find(CLOSE) {
            let end = after_open + rel_end;
            let title = raw[after_open..end]
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string();
            let mut rest = String::with_capacity(raw.len());
            rest.push_str(&raw[..start]);
            rest.push_str(&raw[end + CLOSE.len()..]);
            let cleaned = rest.trim().to_string();
            let valid_title = (!title.is_empty()).then(|| title.chars().take(72).collect());
            return (
                valid_title,
                if cleaned.is_empty() {
                    raw.to_string()
                } else {
                    cleaned
                },
            );
        }
    }
    (None, raw.to_string())
}

// Título tirado do próprio pedido, para a thread ter nome antes (ou na falta) do que o agente sugere.
fn title_from_request(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let block = lines.iter().rposition(|line| *line == ATTACHMENTS_HEADER).unwrap_or(lines.len());
    let names: Vec<&str> = lines[block..].iter().filter_map(|line| attachment_name(line)).collect();
    let request = lines[..block]
        .iter()
        .filter(|line| !line.starts_with('>'))
        .map(|line| clean_line(line, &names))
        .find(|line| !line.is_empty());
    request.or_else(|| names.first().map(|name| name.to_string())).map(|title| clip_at_word(&title))
}

fn attachment_name(item: &str) -> Option<&str> {
    let (head, _) = item.strip_prefix("- ")?.rsplit_once("): ")?;
    head.rsplit_once(" (").map(|(name, _)| name)
}

fn clean_line(line: &str, attachment_names: &[&str]) -> String {
    let unmarked = attachment_names
        .iter()
        .fold(line.to_string(), |text, name| text.replace(&format!("[{name}]"), " "));
    unmarked.split_whitespace().skip_while(|word| word.starts_with('@')).collect::<Vec<_>>().join(" ")
}

fn clip_at_word(title: &str) -> String {
    let Some((cut, _)) = title.char_indices().nth(REQUEST_TITLE_MAX_CHARS) else {
        return title.to_string();
    };
    let head = &title[..cut];
    let head = head.rsplit_once(' ').map_or(head, |(words, _)| words);
    format!("{}…", head.trim_end_matches([',', '.', ';', ':']))
}

fn first_request(db: &Db, room_id: &str) -> Option<String> {
    let history = db.list_ephemeral_messages(room_id, i64::MAX).ok()?;
    history.into_iter().find(|message| message.from_agent == USER).map(|message| message.text)
}

// Só o nome de espera ou o tirado do primeiro pedido podem ser trocados: o resto é escolha do usuário.
pub(super) fn is_replaceable_title(title: &str, first_request: &str) -> bool {
    is_default_room_title(title) || title_from_request(first_request).as_deref() == Some(title)
}

fn rename_and_announce(app: &AppHandle, db: &Db, room_id: &str, title: &str) -> Option<String> {
    let room = db.rename_ephemeral_room(room_id, title).ok()?;
    let renamed = EphemeralRoomRenamedEvent { room_id: room.id, title: room.title.clone() };
    let _ = app.emit(EPHEMERAL_ROOM_RENAMED_EVENT, renamed);
    Some(room.title)
}

// Devolve o nome novo quando a thread ainda não tinha um.
pub(super) fn name_from_request(app: &AppHandle, db: &Db, room_id: &str, request: &str) -> Option<String> {
    let room = db.read_ephemeral_room(room_id).ok().flatten()?;
    if !is_default_room_title(&room.title) {
        return None;
    }
    let request = first_request(db, room_id).unwrap_or_else(|| request.to_string());
    rename_and_announce(app, db, room_id, &title_from_request(&request)?)
}

pub(crate) fn apply_agent_title(app: &AppHandle, db: &Db, room_id: &str, title: &str) -> Option<String> {
    let room = db.read_ephemeral_room(room_id).ok().flatten()?;
    if !is_replaceable_title(&room.title, &first_request(db, room_id)?) {
        return None;
    }
    rename_and_announce(app, db, room_id, title)
}

#[cfg(test)]
#[path = "../../../tests/ephemeral_title_tests.rs"]
mod tests;
