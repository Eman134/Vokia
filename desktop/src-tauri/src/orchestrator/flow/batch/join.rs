use std::collections::HashSet;

use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry, Team};
use crate::db::{FlowEdge, OrchestrationSnapshot, FLOW_END, GATEWAY_PARALLEL, LINK_FLOW};
use crate::events::{AgentState, DecisionKind, Speaker};
use crate::i18n::locale_from_app;
use crate::mcp::SlotDecision;
use crate::orchestration::policy::{
    HUMAN_GATE_END, HUMAN_GATE_NEVER, REVIEW_BATCH_TITLE, REVIEW_TASK_TITLE,
};
use crate::orchestration::snapshot::{flow_target, node_id, placement_of};
use crate::orchestrator::economy;
use crate::orchestrator::emit::{
    emit_message, emit_state, MessageScope,
};
use crate::orchestrator::error::FlowError;
use crate::orchestrator::turns::open_decision;
use crate::state::{AppState, Batch, RequestContext};

use super::branch_wake::has_pending_plan_stages;
use super::branches::{count_branch, mark_flow_end};
use super::leader_wake::wake_leader_if_needed;
use super::merge::{merge_batch_activity, merge_batch_usage};
use super::super::{dispatch_request, load_orchestration};

// Sem configuração de gate, a junção segue o padrão do projeto: revisão a cada lote.
pub(super) const HUMAN_GATE_LOTE: &str = "lote";

// Junção: uma entrada do líder com o resultado de cada troca, e o human_gate dispara com ela.
pub(super) fn join_batch(
    app: &AppHandle,
    state: &AppState,
    batch: Batch,
    from_seal: bool,
) -> Result<(), FlowError> {
    let count = batch.results.len();
    let text = batch
        .results
        .iter()
        .map(|(name, text)| format!("{name}: {text}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let merged_activity = merge_batch_activity(&batch.activities);
    let merged_usage = merge_batch_usage(&batch.usages);
    emit_message(
        app,
        batch.project_id,
        Speaker::from(batch.leader.clone()),
        Speaker::User,
        &text,
        MessageScope {
            channel_id: batch.channel_id,
            item_id: batch.item_id.as_deref(),
        },
        merged_activity,
        None,
        merged_usage,
    )?;
    let snapshot = load_orchestration(app)?;
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(FlowError::Team)?;
    let join = match &batch.returns_to {
        Some(requester) => Some(JoinExit::Agent(requester.clone())),
        None => snapshot
            .as_ref()
            .and_then(|snapshot| join_target(snapshot, &team, &batch)),
    };
    // A junção sai para o fim: os ramos paralelos não passam pelo laço de turnos (que marca o fim), então a junção
    // marca; a validação final abre em release_branch, quando o último ramo do card termina.
    if let (Some(JoinExit::End), Some(item)) = (&join, batch.item_id.as_deref()) {
        let last = batch.returned.last().unwrap_or(&batch.leader);
        mark_flow_end(state, batch.project_id, item, last)?;
        return emit_state(
            app,
            batch.project_id,
            batch.leader,
            AgentState::Idle,
            batch.item_id.as_deref(),
        );
    }
    if let Some(JoinExit::Agent(target)) = join {
        let max_instances = snapshot
            .as_ref()
            .and_then(|snapshot| placement_of(snapshot, &target))
            .map_or(1, |placement| state.economy.max_instances_of(placement.max_instances));
        let max_parallel = economy::max_parallel_of(state, snapshot.as_ref());
        let context = RequestContext::new(None, batch.item_id.clone(), batch.channel_id);
        count_branch(state, batch.project_id, batch.item_id.as_deref())?;
        dispatch_request(
            app,
            state,
            batch.project_id,
            &target,
            &crate::i18n::format(locale_from_app(app), "orchestrator.wake.branchResults", &[("results", &text)]),
            context,
            max_instances,
            max_parallel,
        )?;
        return emit_state(
            app,
            batch.project_id,
            batch.leader,
            AgentState::Idle,
            batch.item_id.as_deref(),
        );
    }
    let gate = snapshot.as_ref().map_or(HUMAN_GATE_LOTE, |snapshot| {
        snapshot.settings.human_gate.as_str()
    });
    let pending_stages = batch
        .item_id
        .as_deref()
        .is_some_and(|item| has_pending_plan_stages(app, batch.project_id, item));
    if gate == HUMAN_GATE_NEVER || (gate == HUMAN_GATE_END && pending_stages) {
        let wake_text = match batch.item_id.as_deref() {
            Some(item) => crate::i18n::format(locale_from_app(app), "orchestrator.wake.branchesReturnedCard", &[("item", item), ("results", &text)]),
            None => crate::i18n::format(locale_from_app(app), "orchestrator.wake.branchesReturned", &[("results", &text)]),
        };
        let from_agent = batch.returned.last().unwrap_or(&batch.leader);
        wake_leader_if_needed(
            app,
            state,
            batch.project_id,
            &batch.leader,
            from_agent,
            batch.item_id.as_deref(),
            batch.channel_id,
            wake_text,
            from_seal,
        );
        return emit_state(
            app,
            batch.project_id,
            batch.leader,
            AgentState::Idle,
            batch.item_id.as_deref(),
        );
    }
    let title = if gate == HUMAN_GATE_END {
        REVIEW_TASK_TITLE
    } else {
        REVIEW_BATCH_TITLE
    };
    open_decision(
        app,
        state,
        &batch.leader,
        batch.project_id,
        batch.item_id.as_deref(),
        &batch.objective,
        SlotDecision {
            kind: DecisionKind::Revisao,
            title: title.to_string(),
            detail: crate::i18n::format(locale_from_app(app), "orchestrator.wake.batchReviewDetail", &[("count", &count.to_string())]),
            options: Vec::new(),
            questions: Vec::new(),
        },
    )?;
    emit_state(
        app,
        batch.project_id,
        batch.leader,
        AgentState::Waiting,
        batch.item_id.as_deref(),
    )
}

pub(super) enum JoinExit {
    Agent(Agent),
    End,
}

// Gateway paralelo de junção (2 ou mais entradas, uma saída) cujas entradas vêm todas dos ramos do lote: o destino da
// saída (um agente ou o fim do fluxo) recebe os resultados quando o último ramo volta.
pub(super) fn join_target(snapshot: &OrchestrationSnapshot, team: &Team, batch: &Batch) -> Option<JoinExit> {
    let branches: HashSet<&str> = batch.dispatched.iter().map(node_id).collect();
    let flow_edges = |from: bool, gateway: &str| -> Vec<&FlowEdge> {
        snapshot
            .edges
            .iter()
            .filter(|edge| {
                edge.link == LINK_FLOW
                    && if from {
                        edge.from_node == gateway
                    } else {
                        edge.to_node == gateway
                    }
            })
            .collect()
    };
    snapshot
        .gateways
        .iter()
        .filter(|gateway| gateway.kind == GATEWAY_PARALLEL)
        .find_map(|gateway| {
            let entries = flow_edges(false, &gateway.id);
            let exits = flow_edges(true, &gateway.id);
            let from_branches = entries.len() >= 2
                && entries
                    .iter()
                    .all(|edge| branches.contains(edge.from_node.as_str()));
            match exits.as_slice() {
                [exit] if from_branches && exit.to_node == FLOW_END => Some(JoinExit::End),
                [exit] if from_branches => flow_target(team, &exit.to_node)
                    .cloned()
                    .map(JoinExit::Agent),
                _ => None,
            }
        })
}
