use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::db::{
    DbState, EphemeralMember, EphemeralMessage, EphemeralRoom, NewEphemeralRoom,
    PromoteEphemeralResult,
};
use crate::i18n::{self, locale_from_app};
use crate::providers::ProviderRegistry;
use crate::silent_process::configure_tokio_command;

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
    let user_label = i18n::text(locale, "ephemeral.userLabel");
    let mut prompt = String::new();
    if !room.instructions.trim().is_empty() {
        prompt.push_str(i18n::text(locale, "ephemeral.roomInstructions"));
        prompt.push('\n');
        prompt.push_str(room.instructions.trim());
        prompt.push_str("\n\n");
    }
    if !agent_instructions.trim().is_empty() {
        prompt.push_str(i18n::text(locale, "ephemeral.agentInstructions"));
        prompt.push('\n');
        prompt.push_str(agent_instructions.trim());
        prompt.push_str("\n\n");
    }
    if !history.is_empty() {
        prompt.push_str(i18n::text(locale, "ephemeral.history"));
        prompt.push('\n');
        for msg in &history {
            let role = if msg.from_agent == "user" { user_label } else { &msg.from_agent };
            prompt.push_str(&format!("{role}: {}\n", msg.text));
        }
        prompt.push('\n');
    }
    prompt.push_str(&format!("{user_label}: {clean_text}"));

    let exec_mode = execution_mode.as_deref().unwrap_or("auto");
    let args = build_ephemeral_cli_args(&provider_id, exec_mode, chosen_model.as_deref(), prompt);

    // stdin fechado: um CLI que esperasse entrada deixaria a conversa presa.
    let output = configure_tokio_command(Path::new(&command_name))
        .args(&args)
        .current_dir(&cwd)
        .stdin(Stdio::null())
        .kill_on_drop(true)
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
                    let code = out.status.code().map(|code| code.to_string()).unwrap_or_else(|| "?".to_string());
                    i18n::format(locale, "ephemeral.cliExit", &[("command", &command_name), ("code", &code)])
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
            error: Some(i18n::format(locale, "ephemeral.cliFailed", &[("command", &command_name), ("error", &e.to_string())])),
        }),
    }
}

fn build_ephemeral_cli_args(
    provider_id: &str,
    exec_mode: &str,
    chosen_model: Option<&str>,
    prompt: String,
) -> Vec<String> {
    let mut args = Vec::<String>::new();
    match provider_id {
        "codex" => {
            args.push("exec".to_string());
            if exec_mode == "bypass" {
                args.push("--dangerously-bypass-approvals-and-sandbox".to_string());
            } else if exec_mode == "auto" {
                args.push("--full-auto".to_string());
            }
            if let Some(m) = chosen_model {
                args.push("--model".to_string());
                args.push(m.to_string());
            }
            args.push(prompt);
        }
        "antigravity" | "agy" => {
            if exec_mode == "bypass" {
                args.push("--dangerously-skip-permissions".to_string());
            } else {
                args.push("--sandbox".to_string());
                args.push("--mode".to_string());
                let agy_mode = match exec_mode {
                    "planejamento" | "manual" => "plan",
                    _ => "accept-edits",
                };
                args.push(agy_mode.to_string());
            }
            if let Some(m) = chosen_model {
                args.push("--model".to_string());
                args.push(m.to_string());
            }
            args.push("-p".to_string());
            args.push(prompt);
        }
        "gemini" | "gemini-cli" => {
            if exec_mode == "bypass" {
                args.push("--yolo".to_string());
            } else if exec_mode == "auto" {
                args.push("--approval-mode".to_string());
                args.push("auto_edit".to_string());
            }
            if let Some(m) = chosen_model {
                args.push("-m".to_string());
                args.push(m.to_string());
            }
            args.push("-p".to_string());
            args.push(prompt);
        }
        "opencode" => {
            args.push("run".to_string());
            if let Some(m) = chosen_model {
                args.push("-m".to_string());
                args.push(m.to_string());
            }
            args.push(prompt);
        }
        _ => {
            args.push("-p".to_string());
            let perm_mode = match exec_mode {
                "planejamento" => "plan",
                "manual" => "default",
                "bypass" => "bypassPermissions",
                _ => "acceptEdits",
            };
            args.push("--permission-mode".to_string());
            args.push(perm_mode.to_string());
            if let Some(m) = chosen_model {
                args.push("--model".to_string());
                args.push(m.to_string());
            }
            args.push(prompt);
        }
    }
    args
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
    use super::build_ephemeral_cli_args;

    #[test]
    fn antigravity_uses_agy_flags_instead_of_claude_permission_mode() {
        let auto_args = build_ephemeral_cli_args("antigravity", "auto", Some("gemini-2.5-pro"), "eai".into());
        assert_eq!(
            auto_args,
            vec![
                "--sandbox",
                "--mode",
                "accept-edits",
                "--model",
                "gemini-2.5-pro",
                "-p",
                "eai",
            ]
        );
        assert!(!auto_args.iter().any(|a| a == "--permission-mode" || a == "acceptEdits"));

        let plan_args = build_ephemeral_cli_args("agy", "planejamento", None, "oi".into());
        assert_eq!(plan_args, vec!["--sandbox", "--mode", "plan", "-p", "oi"]);

        let bypass_args = build_ephemeral_cli_args("antigravity", "bypass", None, "oi".into());
        assert_eq!(bypass_args, vec!["--dangerously-skip-permissions", "-p", "oi"]);
    }
}
