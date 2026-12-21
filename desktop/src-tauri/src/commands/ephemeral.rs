use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::db::{
    DbState, EphemeralMessage, EphemeralRoom, NewEphemeralRoom, PromoteEphemeralResult,
};
use crate::providers::ProviderRegistry;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralTurnResult {
    pub user_message: EphemeralMessage,
    pub assistant_message: Option<EphemeralMessage>,
    pub error: Option<String>,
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
    providers: State<'_, ProviderRegistry>,
    room_id: String,
    text: String,
) -> Result<EphemeralTurnResult, String> {
    let clean_text = text.trim().to_string();
    if clean_text.is_empty() {
        return Err("A mensagem não pode ser vazia.".to_string());
    }

    let (room, history, cwd, chosen_provider, chosen_model, agent_instructions) = {
        let db = db.require().map_err(|e| e.to_string())?;
        let room = db
            .read_ephemeral_room(&room_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Sala {room_id} não encontrada."))?;
        let history = db
            .list_ephemeral_messages(&room_id, 24)
            .unwrap_or_default();

        let cwd = match room.project_id {
            Some(pid) => db
                .project(pid)
                .map(|p| PathBuf::from(p.path))
                .unwrap_or_else(|_| scratch_dir_for(&app, &room_id)),
            None => scratch_dir_for(&app, &room_id),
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

    let provider_id = chosen_provider.unwrap_or_else(|| "claude".to_string());
    let command_name = providers
        .get(&provider_id)
        .map(|p| p.default_command)
        .unwrap_or_else(|_| match provider_id.as_str() {
            "codex" => "codex".to_string(),
            "gemini" | "gemini-cli" => "gemini".to_string(),
            "opencode" => "opencode".to_string(),
            "antigravity" => "agy".to_string(),
            _ => "claude".to_string(),
        });

    let _ = std::fs::create_dir_all(&cwd);

    // Build compact conversational prompt including room/agent instructions and recent history.
    let mut prompt = String::new();
    if !room.instructions.trim().is_empty() {
        prompt.push_str("Instruções da conversa:\n");
        prompt.push_str(room.instructions.trim());
        prompt.push_str("\n\n");
    }
    if !agent_instructions.trim().is_empty() {
        prompt.push_str("Instruções do agente:\n");
        prompt.push_str(agent_instructions.trim());
        prompt.push_str("\n\n");
    }
    if !history.is_empty() {
        prompt.push_str("Histórico recente:\n");
        for msg in &history {
            let role = if msg.from_agent == "user" {
                "Usuário"
            } else {
                &msg.from_agent
            };
            prompt.push_str(&format!("{role}: {}\n", msg.text));
        }
        prompt.push('\n');
    }
    prompt.push_str(&format!("Usuário: {clean_text}"));

    let mut args = Vec::<String>::new();
    match provider_id.as_str() {
        "codex" => {
            args.push("exec".to_string());
            if let Some(m) = chosen_model.as_deref() {
                args.push("--model".to_string());
                args.push(m.to_string());
            }
            args.push(prompt);
        }
        "gemini" | "gemini-cli" => {
            if let Some(m) = chosen_model.as_deref() {
                args.push("-m".to_string());
                args.push(m.to_string());
            }
            args.push("-p".to_string());
            args.push(prompt);
        }
        "opencode" => {
            args.push("run".to_string());
            if let Some(m) = chosen_model.as_deref() {
                args.push("-m".to_string());
                args.push(m.to_string());
            }
            args.push(prompt);
        }
        _ => {
            args.push("-p".to_string());
            if let Some(m) = chosen_model.as_deref() {
                args.push("--model".to_string());
                args.push(m.to_string());
            }
            args.push(prompt);
        }
    }

    let output = tokio::process::Command::new(&command_name)
        .args(&args)
        .current_dir(&cwd)
        .output()
        .await;

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if out.status.success() && !stdout.is_empty() {
                let db = db.require().map_err(|e| e.to_string())?;
                let assistant_message = db
                    .append_ephemeral_message(
                        &room_id,
                        &target_label,
                        "user",
                        &stdout,
                        None,
                        None,
                    )
                    .map_err(|e| e.to_string())?;
                Ok(EphemeralTurnResult {
                    user_message,
                    assistant_message: Some(assistant_message),
                    error: None,
                })
            } else {
                let err = if !stderr.is_empty() {
                    stderr
                } else if !stdout.is_empty() {
                    stdout
                } else {
                    format!("CLI '{command_name}' terminou com código {:?}.", out.status.code())
                };
                Ok(EphemeralTurnResult {
                    user_message,
                    assistant_message: None,
                    error: Some(err),
                })
            }
        }
        Err(e) => Ok(EphemeralTurnResult {
            user_message,
            assistant_message: None,
            error: Some(format!("Falha ao executar '{command_name}': {e}")),
        }),
    }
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
