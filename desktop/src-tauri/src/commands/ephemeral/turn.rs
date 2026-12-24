use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::agents::AgentRegistry;
use crate::db::{DbState, EphemeralMessage};
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::ephemeral_context::{
    build_consistent_prompt, build_flow_context_anchor, delegated_prompt, match_room_flow,
};
use crate::orchestrator::ephemeral_routing::{
    build_roster_summary, pick_initial_member, resolve_member,
};
use crate::orchestrator::ephemeral_turn::{
    clear_ephemeral_in_flight, has_ephemeral_session, mark_ephemeral_in_flight,
    run_ephemeral_turn, EphemeralTurnRequest, InFlightEphemeralTurn,
};

use super::delegation::{
    collect_approved_delegations, emit_assistant_message, run_parallel_delegations,
    DelegationFilterArgs, ParallelBatchArgs,
};
use super::rooms::scratch_dir_for;
use super::title::{extract_thread_title, fallback_title_from_text, is_default_room_title};
use super::{
    EphemeralTurnAgentEvent, EphemeralTurnResult, EphemeralUserMessageEvent,
    EPHEMERAL_TURN_AGENT_EVENT, EPHEMERAL_USER_MESSAGE_EVENT,
};

const MAX_DELEGATION_HOPS: usize = 4;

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
                        && room
                            .members
                            .iter()
                            .any(|m| m.agent_id.eq_ignore_ascii_case(leader_id))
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
    let mut opening_prompt = initial_resuming.then(|| {
        build_consistent_prompt(
            &initial_flow_anchor,
            &history,
            &current_member.agent_id,
            user_label,
            &clean_text,
            false,
            needs_auto_title,
        )
    });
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
                opening_prompt: opening_prompt.take(),
                user_text: current_user_text.clone(),
                room_instructions: room.instructions.clone(),
                agent_instructions: current_member.instructions.clone(),
                flow_context,
                roster_summary,
            },
        )
        .await;

        let out = match turn_result {
            Ok(out) => out,
            Err(err) => {
                return Ok(EphemeralTurnResult {
                    user_message,
                    assistant_message: last_assistant_message,
                    error: Some(err),
                    room_title: resolved_room_title,
                });
            }
        };

        let reply_text = out.text.trim().to_string();
        let (extracted_title, clean_reply) = if hop == 0 && needs_auto_title {
            extract_thread_title(&reply_text)
        } else {
            (None, reply_text)
        };

        let db_conn = db.require().map_err(|e| e.to_string())?;
        if hop == 0 && needs_auto_title {
            let candidate = extracted_title.or_else(|| fallback_title_from_text(&clean_text));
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

        let approved = collect_approved_delegations(DelegationFilterArgs {
            app,
            provider_id: &provider_id,
            from_agent: &current_member.agent_id,
            clean_reply,
            clean_text: &clean_text,
            raw_mcp: out.delegations,
            team: team.as_ref(),
        })
        .await;

        if !approved.visible_reply.trim().is_empty() || approved.items.is_empty() {
            let assistant_message = db_conn
                .append_ephemeral_message(
                    &room_id,
                    &current_member.agent_id,
                    "user",
                    approved.visible_reply.trim(),
                    activity_json.as_deref(),
                    usage_json.as_deref(),
                )
                .map_err(|e| e.to_string())?;
            last_assistant_message = Some(emit_assistant_message(app, &room_id, assistant_message));
        }

        if approved.items.is_empty() || hop + 1 >= MAX_DELEGATION_HOPS {
            break;
        }

        if approved.items.len() > 1 {
            let batch = run_parallel_delegations(ParallelBatchArgs {
                app,
                db,
                db_conn,
                locale,
                room: &room,
                team: team.as_ref(),
                orchestration: orchestration_snapshot.as_ref(),
                cwd: &cwd,
                exec_mode: &exec_mode,
                from_agent_id: &current_member.agent_id,
                from_agent_name: &current_member.agent_name,
                original_user_text: &clean_text,
                delegations: approved.items,
            })
            .await?;
            if let Some(msg) = batch.last_message {
                last_assistant_message = Some(msg);
            }
            if approved.wait_for_synthesis && !batch.replies.is_empty() && hop + 1 < MAX_DELEGATION_HOPS {
                let summary_block = batch
                    .replies
                    .iter()
                    .map(|(name, text)| format!("### {name}\n{text}"))
                    .collect::<Vec<_>>()
                    .join("\n\n");
                current_prompt = i18n::format(
                    locale,
                    "ephemeral.synthesisPrompt",
                    &[("replies", &summary_block)],
                );
                continue;
            }
            break;
        }

        let (target_id, delegation_request) = approved.items.into_iter().next().unwrap();
        let handoff = db_conn
            .append_ephemeral_message(
                &room_id,
                &current_member.agent_id,
                &target_id,
                &delegation_request,
                None,
                None,
            )
            .map_err(|e| e.to_string())?;
        last_assistant_message = Some(emit_assistant_message(app, &room_id, handoff));

        let prev_name = current_member.agent_name.clone();
        current_member = resolve_member(&target_id, &room, team.as_ref(), Some(db_conn));
        current_user_text = delegation_request.clone();
        current_prompt = delegated_prompt(locale, &prev_name, &delegation_request, &clean_text);
    }

    Ok(EphemeralTurnResult {
        user_message,
        assistant_message: last_assistant_message,
        error: None,
        room_title: resolved_room_title,
    })
}
