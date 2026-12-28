use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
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
use crate::orchestrator::ephemeral_runtime::stop_ephemeral_turn;
use crate::orchestrator::ephemeral_turn::{run_ephemeral_turn, EphemeralTurnOutput};

use super::room_turn::{RoomTurn, USER};
use super::{EphemeralBranchFinishedEvent, EPHEMERAL_BRANCH_FINISHED_EVENT};

// Teto de agentes rodando ao mesmo tempo; os demais esperam a vez, sem sair do envio.
const MAX_PARALLEL_DELEGATIONS: usize = 8;
// Profundidade máxima de sub-delegações dentro de um ramo (ex.: Ember -> Argo -> Lumen/Vigil).
const MAX_DELEGATION_DEPTH: usize = 3;
// Quantas rodadas de continuação um mesmo agente do ramo pode fazer após receber retornos.
const MAX_BRANCH_CONTINUATIONS: usize = 4;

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

fn format_replies_block(replies: &[(String, String)]) -> String {
    replies
        .iter()
        .map(|(name, text)| format!("### {name}\n{text}"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

async fn abort_delegation_batch(
    room_id: &str,
    branches: &mut JoinSet<Result<EphemeralTurnOutput, String>>,
) {
    stop_ephemeral_turn(room_id);
    branches.abort_all();
    while branches.join_next().await.is_some() {}
}

impl RoomTurn<'_> {
    // Devolve o que cada agente respondeu. Quem falha também aparece: some calado, o usuário e a síntese achariam que
    // todos responderam. Sub-delegações feitas por qualquer ramo também são executadas antes de devolver à síntese.
    pub(super) async fn run_parallel_delegations(
        &mut self,
        delegations: Vec<(String, String)>,
    ) -> Result<Vec<(String, String)>, String> {
        let from = self.member.clone();
        self.run_delegation_batch(&from, delegations, 1).await
    }

    fn run_delegation_batch<'a>(
        &'a mut self,
        from: &'a ResolvedMember,
        delegations: Vec<(String, String)>,
        depth: usize,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<(String, String)>, String>> + Send + 'a>> {
        Box::pin(async move {
            let mut branches = JoinSet::new();
            let mut members = HashMap::new();
            let slots = Arc::new(Semaphore::new(MAX_PARALLEL_DELEGATIONS));
            let announces = delegations.len() == 1;
            let history = self.current_history()?;
            for (target, request) in delegations {
                if let Err(error) = self.post(&from.agent_id, &target, &request, None) {
                    abort_delegation_batch(&self.room.id, &mut branches).await;
                    return Err(error);
                }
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
                let finished = EphemeralBranchFinishedEvent {
                    room_id: self.room.id.clone(),
                    agent_id: member.agent_id.clone(),
                };
                let _ = self.app.emit(EPHEMERAL_BRANCH_FINISHED_EVENT, finished);
                match self.settle_branch(&member, result, depth).await {
                    Ok(Some((speaker_name, text))) => replies.push((speaker_name, text)),
                    Ok(None) => {}
                    Err(error) => {
                        abort_delegation_batch(&self.room.id, &mut branches).await;
                        return Err(error);
                    }
                }
            }
            Ok(replies)
        })
    }

    async fn settle_branch(
        &mut self,
        member: &ResolvedMember,
        mut result: Result<EphemeralTurnOutput, String>,
        depth: usize,
    ) -> Result<Option<(String, String)>, String> {
        for continuation in 0..=MAX_BRANCH_CONTINUATIONS {
            let mut output = match result {
                Ok(output) => output,
                // Parada pelo usuário: o envio inteiro termina com um aviso só.
                Err(_) if self.stop.is_stopped() => return Ok(None),
                Err(error) => {
                    let fields = [("agent", member.agent_name.as_str()), ("error", error.as_str())];
                    let text = i18n::format(self.locale, "ephemeral.branchFailed", &fields);
                    self.post(&member.agent_id, USER, &text, None)?;
                    return Ok(Some((member.agent_name.clone(), text)));
                }
            };

            let approved = collect_approved_delegations(DelegationFilterArgs {
                app: self.app,
                provider_id: &output.provider_id,
                from_agent: &member.agent_id,
                clean_reply: output.text.trim().to_string(),
                clean_text: &self.user_text,
                raw_mcp: std::mem::take(&mut output.delegations),
                team: self.team.as_ref(),
            })
            .await;

            let visible = approved.visible_reply.trim().to_string();
            if !visible.is_empty() || approved.items.is_empty() {
                if !visible.is_empty() {
                    self.post(&member.agent_id, USER, &visible, Some(&output))?;
                }
            }

            let can_recurse = !approved.items.is_empty()
                && depth < MAX_DELEGATION_DEPTH
                && !self.stop.is_stopped();
            if !can_recurse {
                return Ok((!visible.is_empty()).then(|| (member.agent_name.clone(), visible)));
            }

            let sub_replies = self
                .run_delegation_batch(member, approved.items, depth + 1)
                .await?;
            if self.stop.is_stopped() {
                return Ok(None);
            }
            if sub_replies.is_empty() {
                return Ok((!visible.is_empty()).then(|| (member.agent_name.clone(), visible)));
            }

            let block = format_replies_block(&sub_replies);
            // Sem pedido de retorno ao chamador do ramo (ou sem orçamento de continuação), devolve o resultado dos sub-agentes.
            if !approved.wait_for_synthesis || continuation == MAX_BRANCH_CONTINUATIONS {
                if sub_replies.len() == 1 {
                    return Ok(sub_replies.into_iter().next());
                }
                return Ok(Some((member.agent_name.clone(), block)));
            }

            // Retoma o agente do ramo com as respostas dos sub-agentes para continuar (ex.: Argo -> Vigil -> commit).
            let history = self.current_history()?;
            let continue_prompt =
                i18n::format(self.locale, "ephemeral.branchContinuePrompt", &[("replies", &block)]);
            let mut turn = self.request_for(member.clone(), true);
            turn.prompt = continue_prompt;
            turn.opening_prompt = self.delegated_opening(&member.agent_id, &history, &turn.prompt);
            turn.user_text = block;
            result = run_ephemeral_turn(self.app, turn).await;
        }
        Ok(None)
    }
}
