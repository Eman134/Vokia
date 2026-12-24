use std::collections::HashSet;
use std::sync::Arc;
use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::agents::AgentRegistry;
use crate::db::{
    DbState, EphemeralMember, EphemeralMessage, EphemeralRoom, NewEphemeralRoom,
    PromoteEphemeralResult,
};
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::ephemeral_context::{
    build_consistent_prompt, build_flow_context_anchor, match_room_flow,
};
use crate::orchestrator::ephemeral_delegation_gate::{
    validate_delegation, DelegationCheckInput, DelegationSource,
};
use crate::orchestrator::ephemeral_routing::{
    build_roster_summary, extract_text_delegation, pick_initial_member, resolve_member,
};
use crate::orchestrator::ephemeral_turn::{
    clear_ephemeral_in_flight, clear_ephemeral_sessions, has_ephemeral_session,
    mark_ephemeral_in_flight, run_ephemeral_turn, stop_ephemeral_turn as stop_runtime_turn,
    EphemeralTurnRequest, InFlightEphemeralTurn,
};

pub const EPHEMERAL_USER_MESSAGE_EVENT: &str = "ephemeral:user-message";
pub const EPHEMERAL_ASSISTANT_MESSAGE_EVENT: &str = "ephemeral:assistant-message";
pub const EPHEMERAL_TURN_AGENT_EVENT: &str = "ephemeral:turn-agent";
const MAX_DELEGATION_HOPS: usize = 4;
// Teto de agentes rodando ao mesmo tempo; os demais esperam a vez, sem sair do envio.
const MAX_PARALLEL_DELEGATIONS: usize = 8;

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

pub(crate) async fn resume_ephemeral_from_decision(
    app: AppHandle,
    room_id: String,
    agent_id: String,
    answer: String,
) -> Result<EphemeralTurnResult, String> {
    let text = format!("@{agent_id} {answer}");
    execute_ephemeral_turn(&app, room_id, text, None, None, true).await
}

pub(crate) async fn resume_interrupted_ephemeral_turn(
    app: AppHandle,
    turn: InFlightEphemeralTurn,
) -> Result<EphemeralTurnResult, String> {
    execute_ephemeral_turn(
        &app,
        turn.room_id,
        turn.text,
        turn.cwd_override,
        turn.execution_mode,
        false,
    )
    .await
}

#[tauri::command]
pub async fn send_ephemeral_turn(
    app: AppHandle,
    _db: State<'_, DbState>,
    room_id: String,
    text: String,
    cwd_override: Option<String>,
    execution_mode: Option<String>,
) -> Result<EphemeralTurnResult, String> {
    execute_ephemeral_turn(&app, room_id, text, cwd_override, execution_mode, true).await
}

async fn execute_ephemeral_turn(
    app: &AppHandle,
    room_id: String,
    text: String,
    cwd_override: Option<String>,
    execution_mode: Option<String>,
    record_user_message: bool,
) -> Result<EphemeralTurnResult, String> {
    let db = app.state::<DbState>();
    let locale = locale_from_app(app);
    let clean_text = text.trim().to_string();
    if clean_text.is_empty() {
        return Err(i18n::text(locale, "ephemeral.emptyMessage").to_string());
    }

    mark_ephemeral_in_flight(
        app,
        InFlightEphemeralTurn {
            room_id: room_id.clone(),
            text: clean_text.clone(),
            cwd_override: cwd_override.clone(),
            execution_mode: execution_mode.clone(),
        },
    );

    let result = execute_ephemeral_turn_inner(
        app,
        &db,
        locale,
        room_id.clone(),
        clean_text,
        cwd_override,
        execution_mode,
        record_user_message,
    )
    .await;

    clear_ephemeral_in_flight(app, &room_id);
    result
}

#[allow(clippy::too_many_arguments)]
async fn execute_ephemeral_turn_inner(
    app: &AppHandle,
    db: &DbState,
    locale: i18n::Locale,
    room_id: String,
    clean_text: String,
    cwd_override: Option<String>,
    execution_mode: Option<String>,
    record_user_message: bool,
) -> Result<EphemeralTurnResult, String> {
    let team = app
        .try_state::<AgentRegistry>()
        .and_then(|reg| reg.team().ok());

    let (room, history, cwd, orchestration_snapshot, initial_member) = {
        let db = db.require().map_err(|e| e.to_string())?;
        let room = db
            .read_ephemeral_room(&room_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| i18n::format(locale, "ephemeral.roomNotFound", &[("id", &room_id)]))?;
        let history = db
            .list_ephemeral_messages(&room_id, 24)
            .unwrap_or_default();
        let orchestration_snapshot = db.orchestration().ok();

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
                    .unwrap_or_else(|_| scratch_dir_for(app, &room_id)),
                None => scratch_dir_for(app, &room_id),
            },
        };

        let mut initial_member = pick_initial_member(&room, &clean_text, team.as_ref(), Some(db));
        if !clean_text.contains('@') {
            if let Some(flow) = match_room_flow(&room, orchestration_snapshot.as_ref()) {
                if let Some(leader_id) = flow.leader_id.as_deref() {
                    if !initial_member.agent_id.eq_ignore_ascii_case("ember")
                        && room.members.iter().any(|m| m.agent_id.eq_ignore_ascii_case(leader_id))
                    {
                        initial_member = resolve_member(leader_id, &room, team.as_ref(), Some(db));
                    }
                }
            }
        }
        (room, history, cwd, orchestration_snapshot, initial_member)
    };

    let user_message = if record_user_message {
        let msg = {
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
                user_message: msg.clone(),
            },
        );
        msg
    } else {
        history
            .iter()
            .rev()
            .find(|m| m.from_agent == "user")
            .cloned()
            .unwrap_or(EphemeralMessage {
                id: 0,
                room_id: room_id.clone(),
                from_agent: "user".to_string(),
                to_agent: initial_member.agent_name.clone(),
                text: clean_text.clone(),
                activity: None,
                usage: None,
                created_at: 0,
            })
    };

    let _ = std::fs::create_dir_all(&cwd);
    let user_label = i18n::text(locale, "ephemeral.userLabel");
    let needs_auto_title = history.is_empty() && is_default_room_title(&room.title);
    let exec_mode = execution_mode.unwrap_or_else(|| "auto".to_string());

    let mut current_member = initial_member;
    let initial_flow_anchor = build_flow_context_anchor(
        &room,
        team.as_ref(),
        orchestration_snapshot.as_ref(),
        &current_member.agent_id,
    );
    let initial_resuming = has_ephemeral_session(&room_id, &current_member.agent_id);
    let mut current_prompt = build_consistent_prompt(
        &initial_flow_anchor,
        &history,
        &current_member.agent_id,
        user_label,
        &clean_text,
        initial_resuming,
        needs_auto_title,
    );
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
        let flow_context = Some(build_flow_context_anchor(
            &room,
            team.as_ref(),
            orchestration_snapshot.as_ref(),
            &current_member.agent_id,
        ));
        let turn_result = run_ephemeral_turn(
            app,
            EphemeralTurnRequest {
                room_id: room_id.clone(),
                project_id: room.project_id,
                agent_id: current_member.agent_id.clone(),
                agent_name: current_member.agent_name.clone(),
                provider_id: provider_id.clone(),
                model: current_member.model.clone(),
                cwd: cwd.clone(),
                execution_mode: exec_mode.clone(),
                prompt: current_prompt,
                user_text: current_user_text.clone(),
                room_instructions: room.instructions.clone(),
                agent_instructions: current_member.instructions.clone(),
                flow_context,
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

                let db_conn = db.require().map_err(|e| e.to_string())?;
                if hop == 0 && needs_auto_title {
                    let candidate =
                        extracted_title.or_else(|| fallback_title_from_text(&clean_text));
                    resolved_room_title = candidate.and_then(|title| {
                        db_conn
                            .rename_ephemeral_room(&room_id, &title)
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

                // Coleta TODAS as delegações via MCP (deduplicadas por agente); se vazia, faz fallback para `@Nome: pedido`.
                let mut seen_targets = HashSet::new();
                let mut raw_delegations: Vec<(String, String, DelegationSource)> = out
                    .delegations
                    .into_iter()
                    .filter(|d| !d.agent.as_str().eq_ignore_ascii_case(&current_member.agent_id))
                    .filter(|d| seen_targets.insert(d.agent.as_str().to_ascii_lowercase()))
                    .map(|d| (d.agent.as_str().to_string(), d.request, DelegationSource::McpTool))
                    .collect();

                let visible_reply = if raw_delegations.is_empty() {
                    let (vis, text_del) =
                        extract_text_delegation(&clean_reply, &current_member.agent_id, team.as_ref());
                    if let Some((agent, req)) = text_del {
                        raw_delegations.push((
                            agent.as_str().to_string(),
                            req,
                            DelegationSource::TextFallback,
                        ));
                    }
                    vis
                } else {
                    clean_reply
                };

                // Camada de validação (0 tokens por heurística; modelo básico apenas em casos ambíguos).
                let is_parallel_batch = raw_delegations.len() > 1;
                let mut approved_delegations = Vec::new();
                let mut should_wait_for_synthesis = false;
                for (target_id, delegation_request, source) in raw_delegations {
                    let verdict = validate_delegation(
                        app,
                        &DelegationCheckInput {
                            provider_id: &provider_id,
                            from_agent: &current_member.agent_id,
                            target_agent: &target_id,
                            request: &delegation_request,
                            visible_reply: &visible_reply,
                            original_user_text: &clean_text,
                            source,
                            is_parallel_batch,
                        },
                    )
                    .await;
                    if verdict.should_delegate {
                        if verdict.wait_for_reply {
                            should_wait_for_synthesis = true;
                        }
                        approved_delegations.push((target_id, delegation_request));
                    }
                }

                if !visible_reply.trim().is_empty() || approved_delegations.is_empty() {
                    let assistant_message = db_conn
                        .append_ephemeral_message(
                            &room_id,
                            &current_member.agent_id,
                            "user",
                            visible_reply.trim(),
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

                if approved_delegations.is_empty() || hop + 1 >= MAX_DELEGATION_HOPS {
                    break;
                }

                // Multi-delegação paralela: registra todos os handoffs e executa todos os agentes em paralelo.
                if approved_delegations.len() > 1 {
                    let prev_name = current_member.agent_name.clone();
                    let mut join_set = JoinSet::new();
                    let slots = Arc::new(Semaphore::new(MAX_PARALLEL_DELEGATIONS));

                    for (target_id, delegation_request) in approved_delegations {
                        let handoff_message = db_conn
                            .append_ephemeral_message(
                                &room_id,
                                &current_member.agent_id,
                                &target_id,
                                &delegation_request,
                                None,
                                None,
                            )
                            .map_err(|e| e.to_string())?;
                        let _ = app.emit(
                            EPHEMERAL_ASSISTANT_MESSAGE_EVENT,
                            EphemeralAssistantMessageEvent {
                                room_id: room_id.clone(),
                                assistant_message: handoff_message.clone(),
                            },
                        );
                        last_assistant_message = Some(handoff_message);

                        let target_member =
                            resolve_member(&target_id, &room, team.as_ref(), Some(db_conn));
                        let target_provider = target_member
                            .provider_id
                            .clone()
                            .unwrap_or_else(|| "claude".to_string());
                        let branch_prompt = format!(
                            "{prev_name} delegou a você:\n{delegation_request}\n\nPedido original do usuário:\n{clean_text}"
                        );
                        let app_handle = app.clone();
                        let room_id_clone = room_id.clone();
                        let cwd_clone = cwd.clone();
                        let exec_mode_clone = exec_mode.clone();
                        let room_instructions = room.instructions.clone();
                        let project_id = room.project_id;
                        let roster_for_branch =
                            build_roster_summary(&room, team.as_ref(), &target_member.agent_id);
                        let flow_for_branch = Some(build_flow_context_anchor(
                            &room,
                            team.as_ref(),
                            orchestration_snapshot.as_ref(),
                            &target_member.agent_id,
                        ));

                        let slots = Arc::clone(&slots);
                        join_set.spawn(async move {
                            let _slot = slots.acquire_owned().await;
                            let res = run_ephemeral_turn(
                                &app_handle,
                                EphemeralTurnRequest {
                                    room_id: room_id_clone,
                                    project_id,
                                    agent_id: target_member.agent_id.clone(),
                                    agent_name: target_member.agent_name.clone(),
                                    provider_id: target_provider,
                                    model: target_member.model.clone(),
                                    cwd: cwd_clone,
                                    execution_mode: exec_mode_clone,
                                    prompt: branch_prompt,
                                    user_text: delegation_request,
                                    room_instructions,
                                    agent_instructions: target_member.instructions.clone(),
                                    flow_context: flow_for_branch,
                                    roster_summary: roster_for_branch,
                                },
                            )
                            .await;
                            (target_member, res)
                        });
                    }

                    let mut collected_replies: Vec<(String, String)> = Vec::new();
                    while let Some(joined) = join_set.join_next().await {
                        if let Ok((member, Ok(branch_out))) = joined {
                            let branch_reply = branch_out.text.trim();
                            if branch_reply.is_empty() {
                                continue;
                            }
                            collected_replies.push((member.agent_name.clone(), branch_reply.to_string()));
                            let act_json = branch_out
                                .activity
                                .as_ref()
                                .and_then(|a| serde_json::to_string(a).ok());
                            let use_json = branch_out
                                .usage
                                .as_ref()
                                .and_then(|u| serde_json::to_string(u).ok());
                            if let Ok(db_inner) = db.require() {
                                if let Ok(msg) = db_inner.append_ephemeral_message(
                                    &room_id,
                                    &member.agent_id,
                                    "user",
                                    branch_reply,
                                    act_json.as_deref(),
                                    use_json.as_deref(),
                                ) {
                                    let _ = app.emit(
                                        EPHEMERAL_ASSISTANT_MESSAGE_EVENT,
                                        EphemeralAssistantMessageEvent {
                                            room_id: room_id.clone(),
                                            assistant_message: msg.clone(),
                                        },
                                    );
                                    last_assistant_message = Some(msg);
                                }
                            }
                        }
                    }

                    // Se a validação indicou que o coordenador deve aguardar e consolidar, devolve as respostas coletadas a ele.
                    if should_wait_for_synthesis && !collected_replies.is_empty() && hop + 1 < MAX_DELEGATION_HOPS {
                        let summary_block = collected_replies
                            .iter()
                            .map(|(name, text)| format!("### {name}\n{text}"))
                            .collect::<Vec<_>>()
                            .join("\n\n");
                        current_prompt = format!(
                            "Respostas dos agentes delegados:\n\n{summary_block}\n\nConsolide a resposta final para o usuário sem delegar novamente."
                        );
                        continue;
                    }
                    break;
                }

                // Delegação única em cadeia (ex.: Ember -> Argo -> ...): segue o loop para permitir multi-hop.
                let (target_id, delegation_request) = approved_delegations.remove(0);
                let handoff_message = db_conn
                    .append_ephemeral_message(
                        &room_id,
                        &current_member.agent_id,
                        &target_id,
                        &delegation_request,
                        None,
                        None,
                    )
                    .map_err(|e| e.to_string())?;
                let _ = app.emit(
                    EPHEMERAL_ASSISTANT_MESSAGE_EVENT,
                    EphemeralAssistantMessageEvent {
                        room_id: room_id.clone(),
                        assistant_message: handoff_message.clone(),
                    },
                );
                last_assistant_message = Some(handoff_message);

                let prev_name = current_member.agent_name.clone();
                current_member = resolve_member(&target_id, &room, team.as_ref(), Some(db_conn));
                current_user_text = delegation_request.clone();
                current_prompt = format!(
                    "{prev_name} delegou a você:\n{delegation_request}\n\nPedido original do usuário:\n{clean_text}"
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
        clear_ephemeral_sessions(&app, &room_id);
        let scratch_dir = scratch_dir_for(&app, &room_id);
        let _ = std::fs::remove_dir_all(scratch_dir);
    }
    Ok(removed)
}

#[tauri::command]
pub fn clear_ephemeral_messages(
    app: AppHandle,
    db: State<'_, DbState>,
    room_id: String,
) -> Result<(), String> {
    let db = db.require().map_err(|e| e.to_string())?;
    clear_ephemeral_sessions(&app, &room_id);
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
    clear_ephemeral_sessions(&app, &room_id);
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
