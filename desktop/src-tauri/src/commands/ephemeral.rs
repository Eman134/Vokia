use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::agents::AgentRegistry;
use crate::db::{
    DbState, EphemeralMember, EphemeralMessage, EphemeralRoom, NewEphemeralRoom,
    PromoteEphemeralResult,
};
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::ephemeral_routing::{
    build_roster_summary, pick_initial_member, resolve_member,
};
use crate::orchestrator::ephemeral_turn::{
    clear_ephemeral_sessions, run_ephemeral_turn, stop_ephemeral_turn as stop_runtime_turn,
    EphemeralTurnRequest,
};

pub const EPHEMERAL_USER_MESSAGE_EVENT: &str = "ephemeral:user-message";
pub const EPHEMERAL_ASSISTANT_MESSAGE_EVENT: &str = "ephemeral:assistant-message";
pub const EPHEMERAL_TURN_AGENT_EVENT: &str = "ephemeral:turn-agent";
const MAX_DELEGATION_HOPS: usize = 4;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralUserMessageEvent {
    pub room_id: String,
    pub user_message: EphemeralMessage,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralAssistantMessageEvent {
    pub room_id: String,
    pub assistant_message: EphemeralMessage,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralTurnAgentEvent {
    pub room_id: String,
    pub agent_id: String,
    pub agent_name: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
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
pub fn stop_ephemeral_turn(room_id: String) -> bool {
    stop_runtime_turn(&room_id)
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

    let team = app
        .try_state::<AgentRegistry>()
        .and_then(|reg| reg.team().ok());

    let (room, history, cwd, initial_member) = {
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

        let initial_member = pick_initial_member(&room, &clean_text, team.as_ref(), Some(db));
        (room, history, cwd, initial_member)
    };

    let user_message = {
        let db = db.require().map_err(|e| e.to_string())?;
        db.append_ephemeral_message(
            &room_id,
            "user",
            &initial_member.agent_name,
            &clean_text,
            None,
            None,
        )
        .map_err(|e| e.to_string())?
    };

    let _ = app.emit(
        EPHEMERAL_USER_MESSAGE_EVENT,
        EphemeralUserMessageEvent {
            room_id: room_id.clone(),
            user_message: user_message.clone(),
        },
    );

    let _ = std::fs::create_dir_all(&cwd);
    let user_label = i18n::text(locale, "ephemeral.userLabel");
    let needs_auto_title = history.is_empty() && is_default_room_title(&room.title);
    let exec_mode = execution_mode.unwrap_or_else(|| "auto".to_string());

    let mut current_member = initial_member;
    let mut current_prompt = build_initial_prompt(&history, user_label, &clean_text, needs_auto_title);
    let mut current_user_text = clean_text.clone();
    let mut last_assistant_message: Option<EphemeralMessage> = None;
    let mut resolved_room_title: Option<String> = None;

    for hop in 0..MAX_DELEGATION_HOPS {
        let provider_id = current_member
            .provider_id
            .clone()
            .unwrap_or_else(|| "claude".to_string());

        let _ = app.emit(
            EPHEMERAL_TURN_AGENT_EVENT,
            EphemeralTurnAgentEvent {
                room_id: room_id.clone(),
                agent_id: current_member.agent_id.clone(),
                agent_name: current_member.agent_name.clone(),
                provider_id: Some(provider_id.clone()),
                model: current_member.model.clone(),
            },
        );

        let roster_summary = build_roster_summary(&room, team.as_ref(), &current_member.agent_id);
        let turn_result = run_ephemeral_turn(
            &app,
            EphemeralTurnRequest {
                room_id: room_id.clone(),
                project_id: room.project_id,
                agent_id: current_member.agent_id.clone(),
                agent_name: current_member.agent_name.clone(),
                provider_id,
                model: current_member.model.clone(),
                cwd: cwd.clone(),
                execution_mode: exec_mode.clone(),
                prompt: current_prompt,
                user_text: current_user_text.clone(),
                room_instructions: room.instructions.clone(),
                agent_instructions: current_member.instructions.clone(),
                roster_summary,
            },
        )
        .await;

        match turn_result {
            Ok(out) => {
                let reply_text = out.text.trim().to_string();
                let (extracted_title, clean_reply) = if hop == 0 && needs_auto_title {
                    extract_thread_title(&reply_text)
                } else {
                    (None, reply_text)
                };

                let db = db.require().map_err(|e| e.to_string())?;
                if hop == 0 && needs_auto_title {
                    let candidate =
                        extracted_title.or_else(|| fallback_title_from_text(&clean_text));
                    resolved_room_title = candidate.and_then(|title| {
                        db.rename_ephemeral_room(&room_id, &title)
                            .ok()
                            .map(|r| r.title)
                    });
                }

                let activity_json = out
                    .activity
                    .as_ref()
                    .and_then(|a| serde_json::to_string(a).ok());
                let usage_json = out
                    .usage
                    .as_ref()
                    .and_then(|u| serde_json::to_string(u).ok());

                if !clean_reply.is_empty() || out.delegations.is_empty() {
                    let assistant_message = db
                        .append_ephemeral_message(
                            &room_id,
                            &current_member.agent_id,
                            "user",
                            &clean_reply,
                            activity_json.as_deref(),
                            usage_json.as_deref(),
                        )
                        .map_err(|e| e.to_string())?;
                    let _ = app.emit(
                        EPHEMERAL_ASSISTANT_MESSAGE_EVENT,
                        EphemeralAssistantMessageEvent {
                            room_id: room_id.clone(),
                            assistant_message: assistant_message.clone(),
                        },
                    );
                    last_assistant_message = Some(assistant_message);
                }

                let next_delegation = out
                    .delegations
                    .into_iter()
                    .find(|d| !d.agent.as_str().eq_ignore_ascii_case(&current_member.agent_id));
                let Some(delegation) = next_delegation else {
                    break;
                };
                if hop + 1 >= MAX_DELEGATION_HOPS {
                    break;
                }
                let prev_name = current_member.agent_name.clone();
                current_member =
                    resolve_member(delegation.agent.as_str(), &room, team.as_ref(), Some(db));
                current_user_text = delegation.request.clone();
                current_prompt = format!(
                    "{prev_name} delegou a você:\n{}\n\nPedido original do usuário:\n{clean_text}",
                    delegation.request
                );
            }
            Err(err) => {
                return Ok(EphemeralTurnResult {
                    user_message,
                    assistant_message: last_assistant_message,
                    error: Some(err),
                    room_title: resolved_room_title,
                });
            }
        }
    }

    Ok(EphemeralTurnResult {
        user_message,
        assistant_message: last_assistant_message,
        error: None,
        room_title: resolved_room_title,
    })
}

fn build_initial_prompt(
    history: &[EphemeralMessage],
    user_label: &str,
    clean_text: &str,
    needs_auto_title: bool,
) -> String {
    let mut prompt = String::new();
    if !history.is_empty() {
        prompt.push_str("Recent history:\n");
        for msg in history {
            let role = if msg.from_agent == "user" {
                user_label
            } else {
                &msg.from_agent
            };
            prompt.push_str(&format!("{role}: {}\n", msg.text));
        }
        prompt.push('\n');
    }
    prompt.push_str(&format!("{user_label}: {clean_text}"));
    if needs_auto_title {
        prompt.push_str(
            "\n\n[Instruction: On the very first line of your reply, output a concise 3-6 word title summarizing the topic wrapped in <thread_title>...</thread_title> in the same language as the user's message, then write your normal answer starting on the next line.]",
        );
    }
    prompt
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
        clear_ephemeral_sessions(&room_id);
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
    clear_ephemeral_sessions(&room_id);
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
    clear_ephemeral_sessions(&room_id);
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
