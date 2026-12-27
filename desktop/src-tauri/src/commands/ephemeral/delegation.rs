use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::agents::Team;
use crate::i18n;
use crate::orchestrator::ephemeral_prompt::delegated_prompt;
use crate::orchestrator::ephemeral_delegation_gate::{
    validate_delegation, DelegationCheckInput, DelegationSource,
};
use crate::orchestrator::ephemeral_routing::{extract_text_delegation, resolve_member, ResolvedMember};
use crate::orchestrator::ephemeral_turn::{run_ephemeral_turn, EphemeralTurnOutput};

use super::room_turn::{RoomTurn, USER};
use super::{EphemeralBranchFinishedEvent, EPHEMERAL_BRANCH_FINISHED_EVENT};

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

impl RoomTurn<'_> {
    // Devolve o que cada agente respondeu. Quem falha também aparece: some calado, o usuário e a síntese achariam que
    // todos responderam.
    pub(super) async fn run_parallel_delegations(
        &mut self,
        delegations: Vec<(String, String)>,
    ) -> Result<Vec<(String, String)>, String> {
        let mut branches = JoinSet::new();
        let mut members = HashMap::new();
        let slots = Arc::new(Semaphore::new(MAX_PARALLEL_DELEGATIONS));
        let from = self.member.clone();
        let announces = delegations.len() == 1;
        let history = self.current_history()?;
        for (target, request) in delegations {
            self.post(&from.agent_id, &target, &request, None)?;
            let member = resolve_member(&target, &self.room, self.team.as_ref(), Some(self.db));
            let mut turn = self.request_for(member.clone(), announces);
            turn.prompt = delegated_prompt(self.locale, &from.agent_name, &request, &self.user_text);
            turn.opening_prompt = self.delegated_opening(&member.agent_id, &history, &turn.prompt);
            turn.user_text = request;
            let app = self.app.clone();
            let slots = Arc::clone(&slots);
            let branch = branches.spawn(async move {
                let _slot = slots.acquire_owned().await;
                run_ephemeral_turn(&app, turn).await
            });
            members.insert(branch.id(), member);
        }

        let mut replies = Vec::new();
        while let Some(joined) = branches.join_next_with_id().await {
            let (id, result) = match joined {
                Ok((id, result)) => (id, result),
                Err(error) => (error.id(), Err(error.to_string())),
            };
            let Some(member) = members.remove(&id) else {
                continue;
            };
            let finished = EphemeralBranchFinishedEvent { room_id: self.room.id.clone(), agent_id: member.agent_id.clone() };
            let _ = self.app.emit(EPHEMERAL_BRANCH_FINISHED_EVENT, finished);
            if let Some(text) = self.settle_branch(&member, result)? {
                replies.push((member.agent_name, text));
            }
        }
        Ok(replies)
    }

    fn settle_branch(
        &mut self,
        member: &ResolvedMember,
        result: Result<EphemeralTurnOutput, String>,
    ) -> Result<Option<String>, String> {
        match result {
            Ok(output) => {
                let text = output.text.trim().to_string();
                if text.is_empty() {
                    return Ok(None);
                }
                self.post(&member.agent_id, USER, &text, Some(&output))?;
                Ok(Some(text))
            }
            // Parada pelo usuário: o envio inteiro termina com um aviso só.
            Err(_) if self.stop.is_stopped() => Ok(None),
            Err(error) => {
                let fields = [("agent", member.agent_name.as_str()), ("error", error.as_str())];
                let text = i18n::format(self.locale, "ephemeral.branchFailed", &fields);
                self.post(&member.agent_id, USER, &text, None)?;
                Ok(Some(text))
            }
        }
    }
}
