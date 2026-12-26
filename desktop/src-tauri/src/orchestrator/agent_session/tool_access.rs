use crate::agents::Agent;
use crate::db::OrchestrationSnapshot;
use crate::mcp::ToolScope;
use crate::orchestration::snapshot::leader_of;

// Ember, o líder geral e os líderes de time: quem distribui trabalho e administra o Vokia.
pub(super) fn coordinators(orchestration: Option<&OrchestrationSnapshot>) -> Vec<Agent> {
    let mut agents = vec![Agent::ember(), leader_of(orchestration)];
    for t in orchestration.map_or(&[][..], |s| s.teams.as_slice()) {
        if let Some(leader) = t.leader_agent.as_deref().and_then(Agent::from_stored) {
            agents.push(leader);
        }
    }
    agents
}

pub(in crate::orchestrator) fn tool_scope(orchestration: Option<&OrchestrationSnapshot>, agent: &Agent) -> ToolScope {
    if coordinators(orchestration).contains(agent) {
        ToolScope::Coordinator
    } else {
        ToolScope::Worker
    }
}

// O Ember só encaminha: sem Read/Grep/Bash ele não cai em trabalho técnico, que é o que mais consome tokens nele.
pub(in crate::orchestrator) fn has_builtin_tools(agent: &Agent) -> bool {
    agent != &Agent::ember()
}
