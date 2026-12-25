use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::agents::Team;
use crate::db::{Db, DbState, EphemeralMessage, EphemeralRoom, OrchestrationSnapshot};
use crate::i18n;
use crate::orchestrator::ephemeral_context::{build_flow_context_anchor, delegated_prompt};
use crate::orchestrator::ephemeral_delegation_gate::{
    validate_delegation, DelegationCheckInput, DelegationSource,
};
use crate::orchestrator::ephemeral_routing::{
    build_roster_summary, extract_text_delegation, resolve_member,
};
use crate::orchestrator::ephemeral_turn::{run_ephemeral_turn, EphemeralTurnRequest};

use super::{EphemeralAssistantMessageEvent, EPHEMERAL_ASSISTANT_MESSAGE_EVENT};

// Teto de agentes rodando ao mesmo tempo; os demais esperam a vez, sem sair do envio.
const MAX_PARALLEL_DELEGATIONS: usize = 8;

pub(super) struct ApprovedDelegations {
    pub(super) items: Vec<(String, String)>,
    pub(super) visible_reply: String,
    pub(super) wait_for_synthesis: bool,
}

pub(super) struct DelegationFilterArgs<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) provider_id: &'a str,
    pub(super) from_agent: &'a str,
    pub(super) clean_reply: String,
    pub(super) clean_text: &'a str,
    pub(super) raw_mcp: Vec<crate::mcp::Delegation>,
    pub(super) team: Option<&'a Team>,
}

pub(super) async fn collect_approved_delegations(
    args: DelegationFilterArgs<'_>,
) -> ApprovedDelegations {
    let mut seen_targets = HashSet::new();
    let mut raw_delegations: Vec<(String, String, DelegationSource)> = args
        .raw_mcp
        .into_iter()
        .filter(|d| !d.agent.as_str().eq_ignore_ascii_case(args.from_agent))
        .filter(|d| seen_targets.insert(d.agent.as_str().to_ascii_lowercase()))
        .map(|d| (d.agent.as_str().to_string(), d.request, DelegationSource::McpTool))
        .collect();

    let visible_reply = if raw_delegations.is_empty() {
        let (vis, text_del) =
            extract_text_delegation(&args.clean_reply, args.from_agent, args.team);
        if let Some((agent, req)) = text_del {
            raw_delegations.push((
                agent.as_str().to_string(),
                req,
                DelegationSource::TextFallback,
            ));
        }
        vis
    } else {
        args.clean_reply
    };

    // Camada de validação (0 tokens por heurística; modelo básico apenas em casos ambíguos).
    let is_parallel_batch = raw_delegations.len() > 1;
    let mut items = Vec::new();
    let mut wait_for_synthesis = false;
    for (target_id, delegation_request, source) in raw_delegations {
        let verdict = validate_delegation(
            args.app,
            &DelegationCheckInput {
                provider_id: args.provider_id,
                from_agent: args.from_agent,
                target_agent: &target_id,
                request: &delegation_request,
                visible_reply: &visible_reply,
                original_user_text: args.clean_text,
                source,
                is_parallel_batch,
            },
        )
        .await;
        if verdict.should_delegate {
            if verdict.wait_for_reply {
                wait_for_synthesis = true;
            }
            items.push((target_id, delegation_request));
        }
    }

    ApprovedDelegations {
        items,
        visible_reply,
        wait_for_synthesis,
    }
}

pub(crate) fn emit_assistant_message(
    app: &AppHandle,
    room_id: &str,
    assistant_message: EphemeralMessage,
) -> EphemeralMessage {
    let _ = app.emit(
        EPHEMERAL_ASSISTANT_MESSAGE_EVENT,
        EphemeralAssistantMessageEvent {
            room_id: room_id.to_string(),
            assistant_message: assistant_message.clone(),
        },
    );
    assistant_message
}

pub(super) struct ParallelBatchArgs<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) db: &'a DbState,
    pub(super) db_conn: &'a Db,
    pub(super) locale: i18n::Locale,
    pub(super) room: &'a EphemeralRoom,
    pub(super) team: Option<&'a Team>,
    pub(super) orchestration: Option<&'a OrchestrationSnapshot>,
    pub(super) cwd: &'a Path,
    pub(super) exec_mode: &'a str,
    pub(super) from_agent_id: &'a str,
    pub(super) from_agent_name: &'a str,
    pub(super) original_user_text: &'a str,
    pub(super) delegations: Vec<(String, String)>,
}

pub(super) struct ParallelBatchOutcome {
    pub(super) last_message: Option<EphemeralMessage>,
    pub(super) replies: Vec<(String, String)>,
}

pub(super) async fn run_parallel_delegations(
    args: ParallelBatchArgs<'_>,
) -> Result<ParallelBatchOutcome, String> {
    let mut join_set = JoinSet::new();
    let slots = Arc::new(Semaphore::new(MAX_PARALLEL_DELEGATIONS));
    let mut last_message = None;

    for (target_id, delegation_request) in args.delegations {
        let handoff = args
            .db_conn
            .append_ephemeral_message(
                &args.room.id,
                args.from_agent_id,
                &target_id,
                &delegation_request,
                None,
                None,
            )
            .map_err(|e| e.to_string())?;
        last_message = Some(emit_assistant_message(args.app, &args.room.id, handoff));

        let target_member = resolve_member(&target_id, args.room, args.team, Some(args.db_conn));
        let target_provider = target_member
            .provider_id
            .clone()
            .unwrap_or_else(|| "claude".to_string());
        let branch_prompt = delegated_prompt(
            args.locale,
            args.from_agent_name,
            &delegation_request,
            args.original_user_text,
        );
        let app_handle = args.app.clone();
        let room_id_clone = args.room.id.clone();
        let cwd_clone = args.cwd.to_path_buf();
        let exec_mode_clone = args.exec_mode.to_string();
        let room_instructions = args.room.instructions.clone();
        let project_id = args.room.project_id;
        let roster_for_branch =
            build_roster_summary(args.room, args.team, &target_member.agent_id);
        let flow_for_branch = Some(build_flow_context_anchor(
            args.room,
            args.team,
            args.orchestration,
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
                    opening_prompt: None,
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

    let mut replies: Vec<(String, String)> = Vec::new();
    while let Some(joined) = join_set.join_next().await {
        if let Ok((member, Ok(branch_out))) = joined {
            let branch_reply = branch_out.text.trim();
            if branch_reply.is_empty() {
                continue;
            }
            replies.push((member.agent_name.clone(), branch_reply.to_string()));
            let act_json = branch_out
                .activity
                .as_ref()
                .and_then(|a| serde_json::to_string(a).ok());
            let use_json = branch_out
                .usage
                .as_ref()
                .and_then(|u| serde_json::to_string(u).ok());
            if let Ok(db_inner) = args.db.require() {
                if let Ok(msg) = db_inner.append_ephemeral_message(
                    &args.room.id,
                    &member.agent_id,
                    "user",
                    branch_reply,
                    act_json.as_deref(),
                    use_json.as_deref(),
                ) {
                    last_message = Some(emit_assistant_message(args.app, &args.room.id, msg));
                }
            }
        }
    }

    Ok(ParallelBatchOutcome {
        last_message,
        replies,
    })
}
