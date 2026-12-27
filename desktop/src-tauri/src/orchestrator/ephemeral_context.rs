use std::collections::{HashMap, HashSet};

use crate::agents::{Agent, Team as AgentTeam};
use crate::db::{EphemeralRoom, OrchestrationSnapshot};
use crate::i18n::{self, Locale};

const FLOW_RULES_MAX_CHARS: usize = 220;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MatchedFlow {
    pub id: String,
    pub name: String,
    pub leader_id: Option<String>,
    pub final_validation: String,
    pub instructions: String,
    pub member_layers: HashMap<String, String>,
}

/// Identifica qual flow cadastrado na orquestração corresponde aos membros da thread atual.
pub(crate) fn match_room_flow(
    room: &EphemeralRoom,
    snapshot: Option<&OrchestrationSnapshot>,
) -> Option<MatchedFlow> {
    let snapshot = snapshot?;
    if room.members.is_empty() || snapshot.teams.is_empty() {
        return None;
    }

    let room_ids: HashSet<String> = room
        .members
        .iter()
        .map(|m| m.agent_id.to_ascii_lowercase())
        .collect();
    let layer_names: HashMap<&str, &str> = snapshot
        .layers
        .iter()
        .map(|l| (l.id.as_str(), l.name.as_str()))
        .collect();

    let mut best: Option<(usize, usize, MatchedFlow)> = None;
    for flow in &snapshot.teams {
        let mut flow_ids = HashSet::<String>::new();
        let mut member_layers = HashMap::<String, String>::new();
        if let Some(leader) = &flow.leader_agent {
            flow_ids.insert(leader.to_ascii_lowercase());
        }
        for placement in snapshot.placements.iter().filter(|p| p.team_id == flow.id) {
            let id_lower = placement.agent_id.to_ascii_lowercase();
            flow_ids.insert(id_lower.clone());
            if let Some(layer_name) = layer_names.get(placement.layer_id.as_str()) {
                member_layers.insert(id_lower, (*layer_name).to_string());
            }
        }
        if flow_ids.is_empty() {
            continue;
        }
        let overlap = room_ids.intersection(&flow_ids).count();
        // Exige que todos os membros da sala pertençam ao flow (ou que o flow tenha >= 2 membros coincidentes).
        let exact = overlap == room_ids.len() && overlap == flow_ids.len();
        let strong_subset = overlap == room_ids.len() && overlap >= 2;
        if !exact && !strong_subset {
            continue;
        }
        let score = if exact { overlap * 10 + 100 } else { overlap * 10 };
        let diff = flow_ids.len().abs_diff(room_ids.len());
        let candidate = MatchedFlow {
            id: flow.id.clone(),
            name: flow.name.clone(),
            leader_id: flow.leader_agent.clone(),
            final_validation: flow.final_validation.clone(),
            instructions: flow.instructions.clone(),
            member_layers,
        };
        let better = match &best {
            None => true,
            Some((best_score, best_diff, _)) => {
                score > *best_score || (score == *best_score && diff < *best_diff)
            }
        };
        if better {
            best = Some((score, diff, candidate));
        }
    }

    best.map(|(_, _, flow)| flow)
}

// Bloco compacto do flow ou time ativo, para o papel do agente e para a retomada da sessão.
pub(crate) fn build_flow_context_anchor(
    locale: Locale,
    room: &EphemeralRoom,
    team: Option<&AgentTeam>,
    snapshot: Option<&OrchestrationSnapshot>,
    active_agent_id: &str,
) -> String {
    let matched = match_room_flow(room, snapshot);
    let own_name = display_name(active_agent_id, room, team);
    let mut lines = Vec::<String>::new();
    if let Some(flow) = &matched {
        let leader = flow.leader_id.as_deref().map_or(own_name, |id| display_name(id, room, team));
        lines.push(flow_line(locale, flow, &leader));
        if !flow.instructions.trim().is_empty() {
            let rules = clip_line(&flow.instructions, FLOW_RULES_MAX_CHARS);
            lines.push(i18n::format(locale, "ephemeral.flowRules", &[("rules", &rules)]));
        }
    } else if room.members.len() > 1 {
        let count = room.members.len().to_string();
        lines.push(i18n::format(locale, "ephemeral.teamActive", &[("count", &count), ("leader", &own_name)]));
    } else {
        let role = role_suffix(active_agent_id, team);
        return i18n::format(
            locale,
            "ephemeral.agentActive",
            &[("name", &own_name), ("id", active_agent_id), ("role", &role)],
        );
    }
    let count = room.members.len().to_string();
    lines.push(i18n::format(locale, "ephemeral.flowMembers", &[("count", &count)]));
    for member in &room.members {
        lines.push(member_line(locale, room, team, matched.as_ref(), &member.agent_id, active_agent_id));
    }
    lines.join("\n")
}

fn flow_line(locale: Locale, flow: &MatchedFlow, leader: &str) -> String {
    let validation = flow.final_validation.trim();
    let validation = if validation.is_empty() {
        String::new()
    } else {
        i18n::format(locale, "ephemeral.flowValidation", &[("validation", validation)])
    };
    let fields = [("name", flow.name.as_str()), ("leader", leader), ("validation", validation.as_str())];
    i18n::format(locale, "ephemeral.flowActive", &fields)
}

fn member_line(
    locale: Locale,
    room: &EphemeralRoom,
    team: Option<&AgentTeam>,
    flow: Option<&MatchedFlow>,
    agent_id: &str,
    active_agent_id: &str,
) -> String {
    let is_leader = flow.and_then(|flow| flow.leader_id.as_deref()).is_some_and(|id| id.eq_ignore_ascii_case(agent_id));
    let is_self = agent_id.eq_ignore_ascii_case(active_agent_id);
    let tags: Vec<&str> = [(is_leader, "ephemeral.leaderTag"), (is_self, "ephemeral.selfTag")]
        .into_iter()
        .filter_map(|(applies, key)| applies.then(|| i18n::text(locale, key)))
        .collect();
    let tags = if tags.is_empty() { String::new() } else { format!(" [{}]", tags.join(", ")) };
    let layer = flow
        .and_then(|flow| flow.member_layers.get(&agent_id.to_ascii_lowercase()))
        .map(|layer| i18n::format(locale, "ephemeral.memberLayer", &[("layer", layer)]))
        .unwrap_or_default();
    let role = role_suffix(agent_id, team);
    format!("- {} (id: {agent_id}){tags}{role}{layer}", display_name(agent_id, room, team))
}

fn display_name(agent_id: &str, room: &EphemeralRoom, team: Option<&AgentTeam>) -> String {
    if let Some(m) = room
        .members
        .iter()
        .find(|m| m.agent_id.eq_ignore_ascii_case(agent_id))
    {
        if let Some(name) = m.agent_name.as_deref().filter(|s| !s.trim().is_empty()) {
            return name.to_string();
        }
    }
    if let Some(profile) = team.and_then(|t| {
        Agent::from_stored(agent_id)
            .and_then(|a| t.profile(&a))
            .or_else(|| t.named(agent_id).and_then(|a| t.profile(&a)))
    }) {
        return profile.name.clone();
    }
    agent_id.to_string()
}

fn role_suffix(agent_id: &str, team: Option<&AgentTeam>) -> String {
    team.and_then(|t| {
        Agent::from_stored(agent_id)
            .and_then(|a| t.profile(&a))
            .or_else(|| t.named(agent_id).and_then(|a| t.profile(&a)))
    })
    .filter(|profile| !profile.role.is_empty())
    .map(|profile| format!(" — {}", profile.role))
    .unwrap_or_default()
}

pub(super) fn clip_line(text: &str, max_chars: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        return collapsed;
    }
    let mut out: String = collapsed.chars().take(max_chars).collect();
    out.push('…');
    out
}

#[cfg(test)]
#[path = "../../tests/ephemeral_context_tests.rs"]
mod tests;
