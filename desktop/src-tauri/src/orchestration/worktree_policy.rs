use std::collections::HashSet;

use crate::db::OrchestrationSnapshot;

const POLICY_ALWAYS: &str = "sempre";
const POLICY_PARALLEL: &str = "paralelo";
const POLICY_NEVER: &str = "nunca";
pub(crate) const WORKSPACE_WORKTREE: &str = "worktree";
pub(crate) const WORKSPACE_LOCAL: &str = "local";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WorktreeContext {
    pub(crate) has_existing_worktree: bool,
    pub(crate) project_in_use: bool,
    pub(crate) parallel_intent: bool,
}

// Pedido sem card (conversa) roda sempre na pasta do projeto; com card, a política decide.
pub(crate) fn should_use(
    policy: &str,
    context: &WorktreeContext,
    item_id: Option<&str>,
) -> bool {
    if item_id.is_none() {
        return false;
    }
    match policy {
        POLICY_ALWAYS => true,
        POLICY_PARALLEL => {
            context.has_existing_worktree || context.project_in_use || context.parallel_intent
        }
        _ => false,
    }
}

// A escolha feita no card (worktree ou pasta do projeto) vale mais que a política do mapa.
pub(crate) fn policy_for_card<'a>(workspace_mode: Option<&str>, policy: &'a str) -> &'a str {
    match workspace_mode {
        Some(WORKSPACE_WORKTREE) => POLICY_ALWAYS,
        Some(WORKSPACE_LOCAL) => POLICY_NEVER,
        _ => policy,
    }
}

// Detecta se um plano tem etapas concorrentes: duas ou mais com as mesmas dependências normalizadas.
pub(crate) fn plan_has_parallel_stages(dependencies: &[(u32, Vec<u32>)]) -> bool {
    if dependencies.len() <= 1 {
        return false;
    }
    let mut seen = HashSet::with_capacity(dependencies.len());
    for (_, deps) in dependencies {
        let mut normalized = deps.clone();
        normalized.sort_unstable();
        normalized.dedup();
        if !seen.insert(normalized) {
            return true;
        }
    }
    false
}

// Máximo de worktrees que o líder do time pode ter em uso (todos os projetos); None = sem limite próprio.
// Só vale para quem lidera o time: o campo de um agente comum é ignorado.
pub(crate) fn leader_limit(snapshot: &OrchestrationSnapshot, leader: &str) -> Option<i64> {
    let placement = snapshot
        .placements
        .iter()
        .find(|placement| placement.agent_id == leader)?;
    let leads = snapshot
        .teams
        .iter()
        .any(|team| team.id == placement.team_id && team.leader_agent.as_deref() == Some(leader));
    if leads {
        placement.max_worktrees
    } else {
        None
    }
}

#[cfg(test)]
#[path = "../../tests/worktree_policy_tests.rs"]
mod tests;
