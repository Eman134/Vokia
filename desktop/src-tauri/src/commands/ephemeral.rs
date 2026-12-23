use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::{
    DbState, EphemeralMember, EphemeralMessage, EphemeralRoom, NewEphemeralRoom,
    PromoteEphemeralResult,
};
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::ephemeral_turn::{run_ephemeral_turn, EphemeralTurnRequest};

pub const EPHEMERAL_USER_MESSAGE_EVENT: &str = "ephemeral:user-message";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralUserMessageEvent {
    pub room_id: String,
    pub user_message: EphemeralMessage,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralTurnResult {
    pub user_message: EphemeralMessage,
    pub assistant_message: Option<EphemeralMessage>,
    pub error: Option<String>,
    pub room_title: Option<String>,
}

#[tauri::command]
pub fn list_ephemeral_rooms(db: State<'_, DbState>) -> Result<Vec<EphemeralRoom>, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.list_ephemeral_rooms().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_ephemeral_room(
    db: State<'_, DbState>,
    draft: NewEphemeralRoom,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.create_ephemeral_room(&draft).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_ephemeral_room(
    db: State<'_, DbState>,
    room_id: String,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.save_ephemeral_room(&room_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_ephemeral_room_temporary(
    db: State<'_, DbState>,
    room_id: String,
    is_temporary: bool,
    auto_cleanup_hours: Option<i64>,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.set_ephemeral_room_temporary(&room_id, is_temporary, auto_cleanup_hours)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_ephemeral_room_model(
    db: State<'_, DbState>,
    room_id: String,
    provider_id: Option<String>,
    model: Option<String>,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.update_ephemeral_room_model(&room_id, provider_id.as_deref(), model.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_ephemeral_room_members(
    db: State<'_, DbState>,
    room_id: String,
    kind: String,
    members: Vec<EphemeralMember>,
    provider_id: Option<String>,
    model: Option<String>,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.update_ephemeral_room_members(
        &room_id,
        &kind,
        &members,
        provider_id.as_deref(),
        model.as_deref(),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_ephemeral_room_project(
    db: State<'_, DbState>,
    room_id: String,
    project_id: Option<i64>,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.update_ephemeral_room_project(&room_id, project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn rename_ephemeral_room(
    db: State<'_, DbState>,
    room_id: String,
    title: String,
) -> Result<EphemeralRoom, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.rename_ephemeral_room(&room_id, &title)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_ephemeral_messages(
    db: State<'_, DbState>,
    room_id: String,
    limit: Option<i64>,
) -> Result<Vec<EphemeralMessage>, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.list_ephemeral_messages(&room_id, limit.unwrap_or(200))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn append_ephemeral_message(
    db: State<'_, DbState>,
    room_id: String,
    from_agent: String,
    to_agent: String,
    text: String,
) -> Result<EphemeralMessage, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.append_ephemeral_message(&room_id, &from_agent, &to_agent, &text, None, None)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_ephemeral_turn(
    app: AppHandle,
    db: State<'_, DbState>,
    room_id: String,
    text: String,
    cwd_override: Option<String>,
    execution_mode: Option<String>,
) -> Result<EphemeralTurnResult, String> {
    let locale = locale_from_app(&app);
    let clean_text = text.trim().to_string();
    if clean_text.is_empty() {
        return Err(i18n::text(locale, "ephemeral.emptyMessage").to_string());
    }

    let (room, history, cwd, chosen_provider, chosen_model, agent_instructions) = {
        let db = db.require().map_err(|e| e.to_string())?;
        let room = db
            .read_ephemeral_room(&room_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| i18n::format(locale, "ephemeral.roomNotFound", &[("id", &room_id)]))?;
        let history = db
            .list_ephemeral_messages(&room_id, 24)
            .unwrap_or_default();

        let cwd = match cwd_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
        {
            Some(override_dir) => override_dir,
            None => match room.project_id {
                Some(pid) => db
                    .project(pid)
                    .map(|p| PathBuf::from(p.path))
                    .unwrap_or_else(|_| scratch_dir_for(&app, &room_id)),
                None => scratch_dir_for(&app, &room_id),
            },
        };

        // Resolve provider/model from room first, then selected member's project agent profile, then default.
        let mut p_id = room.provider_id.clone().filter(|s| !s.trim().is_empty());
        let mut model = room.model.clone().filter(|s| !s.trim().is_empty());
        let mut agent_instructions = String::new();

        if let Some(member) = room.members.first() {
            if let Some(pid) = member.project_id.or(room.project_id) {
                if let Ok(Some(profile)) = db.read_project_agent(pid, &member.agent_id) {
                    if p_id.is_none() && !profile.cli.trim().is_empty() {
                        p_id = Some(profile.cli);
                    }
                    if model.is_none() && !profile.model.trim().is_empty() {
                        model = Some(profile.model);
                    }
                    agent_instructions = profile.extra_instructions;
                }
            }
        }

        (room, history, cwd, p_id, model, agent_instructions)
    };

    let target_label = room
        .members
        .first()
        .and_then(|m| m.agent_name.clone().or_else(|| Some(m.agent_id.clone())))
        .or_else(|| chosen_provider.clone())
        .unwrap_or_else(|| "assistant".to_string());

    let user_message = {
        let db = db.require().map_err(|e| e.to_string())?;
        db.append_ephemeral_message(&room_id, "user", &target_label, &clean_text, None, None)
            .map_err(|e| e.to_string())?
    };

    let _ = app.emit(
        EPHEMERAL_USER_MESSAGE_EVENT,
        EphemeralUserMessageEvent {
            room_id: room_id.clone(),
            user_message: user_message.clone(),
        },
    );

    let target_agent_id = room
        .members
        .first()
        .map(|m| m.agent_id.clone())
        .or_else(|| chosen_provider.clone())
        .unwrap_or_else(|| "ember".to_string());

    let provider_id = chosen_provider.unwrap_or_else(|| "claude".to_string());
    let _ = std::fs::create_dir_all(&cwd);

    // Build compact conversational prompt including recent history (instructions vão no system prompt do turno).
    let user_label = i18n::text(locale, "ephemeral.userLabel");
    let mut prompt = String::new();
    if !history.is_empty() {
        prompt.push_str(i18n::text(locale, "ephemeral.history"));
        prompt.push('\n');
        for msg in &history {
            let role = if msg.from_agent == "user" { user_label } else { &msg.from_agent };
            prompt.push_str(&format!("{role}: {}\n", msg.text));
        }
        prompt.push('\n');
    }
    let needs_auto_title = history.is_empty() && is_default_room_title(&room.title);
    prompt.push_str(&format!("{user_label}: {clean_text}"));
    if needs_auto_title {
        prompt.push_str(
            "\n\n[Instruction: On the very first line of your reply, output a concise 3-6 word title summarizing the topic wrapped in <thread_title>...</thread_title> in the same language as the user's message, then write your normal answer starting on the next line.]",
        );
    }

    let exec_mode = execution_mode.unwrap_or_else(|| "auto".to_string());
    let turn_result = run_ephemeral_turn(
        &app,
        EphemeralTurnRequest {
            room_id: room_id.clone(),
            project_id: room.project_id,
            agent_id: target_agent_id,
            agent_name: target_label.clone(),
            provider_id,
            model: chosen_model,
            cwd,
            execution_mode: exec_mode,
            prompt,
            user_text: clean_text.clone(),
            room_instructions: room.instructions.clone(),
            agent_instructions,
        },
    )
    .await;

    match turn_result {
        Ok(out) => {
            let reply_text = out.text.trim().to_string();
            let (extracted_title, clean_reply) = if needs_auto_title {
                extract_thread_title(&reply_text)
            } else {
                (None, reply_text)
            };
            let db = db.require().map_err(|e| e.to_string())?;
            let room_title = if needs_auto_title {
                let candidate = extracted_title.or_else(|| fallback_title_from_text(&clean_text));
                candidate.and_then(|title| db.rename_ephemeral_room(&room_id, &title).ok().map(|r| r.title))
            } else {
                None
            };
            let activity_json = out
                .activity
                .as_ref()
                .and_then(|a| serde_json::to_string(a).ok());
            let usage_json = out
                .usage
                .as_ref()
                .and_then(|u| serde_json::to_string(u).ok());
            let assistant_message = db
                .append_ephemeral_message(
                    &room_id,
                    &target_label,
                    "user",
                    &clean_reply,
                    activity_json.as_deref(),
                    usage_json.as_deref(),
                )
                .map_err(|e| e.to_string())?;
            Ok(EphemeralTurnResult {
                user_message,
                assistant_message: Some(assistant_message),
                error: None,
                room_title,
            })
        }
        Err(err) => Ok(EphemeralTurnResult {
            user_message,
            assistant_message: None,
            error: Some(err),
            room_title: None,
        }),
    }
}

fn is_default_room_title(title: &str) -> bool {
    let lower = title.trim().to_lowercase();
    lower.is_empty()
        || lower == "new thread"
        || lower == "nova thread"
        || lower == "nova conversa"
        || lower == "new chat"
}

fn extract_thread_title(raw: &str) -> (Option<String>, String) {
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
            return (valid_title, if cleaned.is_empty() { raw.to_string() } else { cleaned });
        }
    }
    (None, raw.to_string())
}

fn fallback_title_from_text(text: &str) -> Option<String> {
    let first_line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let collapsed = first_line.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    let truncated: String = collapsed.chars().take(48).collect();
    Some(truncated.trim().to_string())
}

fn scratch_dir_for(app: &AppHandle, room_id: &str) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("vokia"))
        .join("ephemeral")
        .join(room_id)
}

#[tauri::command]
pub fn discard_ephemeral_room(
    app: AppHandle,
    db: State<'_, DbState>,
    room_id: String,
) -> Result<bool, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    let removed = db.discard_ephemeral_room(&room_id).map_err(|e| e.to_string())?;
    if removed {
        let scratch_dir = scratch_dir_for(&app, &room_id);
        let _ = std::fs::remove_dir_all(scratch_dir);
    }
    Ok(removed)
}

#[tauri::command]
pub fn clear_ephemeral_messages(
    db: State<'_, DbState>,
    room_id: String,
) -> Result<(), String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.clear_ephemeral_messages(&room_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn promote_ephemeral_room(
    app: AppHandle,
    db: State<'_, DbState>,
    room_id: String,
    target_project_id: i64,
    mode: String,
    name: String,
) -> Result<PromoteEphemeralResult, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    let result = db
        .promote_ephemeral_room(&room_id, target_project_id, &mode, &name)
        .map_err(|e| e.to_string())?;
    let scratch_dir = scratch_dir_for(&app, &room_id);
    let _ = std::fs::remove_dir_all(scratch_dir);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::{extract_thread_title, fallback_title_from_text};

    #[test]
    fn extracts_and_strips_thread_title_tag() {
        let raw = "<thread_title>Configurar Blender MCP</thread_title>\nSim, instale o uv primeiro.";
        let (title, body) = extract_thread_title(raw);
        assert_eq!(title.as_deref(), Some("Configurar Blender MCP"));
        assert_eq!(body, "Sim, instale o uv primeiro.");
        assert_eq!(fallback_title_from_text("Como instalar Blender MCP no Claude?").as_deref(), Some("Como instalar Blender MCP no Claude?"));
    }
}
