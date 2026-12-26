use std::collections::{HashMap, HashSet};

use crate::agents::{Agent, Team as AgentTeam};
use crate::db::{EphemeralMessage, EphemeralRoom, OrchestrationSnapshot};
use crate::i18n::{self, Locale};

const RECENT_VERBATIM_LIMIT: usize = 6;
const DIGEST_LINE_MAX_CHARS: usize = 140;
const RESUME_OTHER_AGENT_LIMIT: usize = 3;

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

/// Gera o bloco compacto e consistente do flow/time ativo para ser passado no system prompt e na retomada de sessão.
pub(crate) fn build_flow_context_anchor(
    room: &EphemeralRoom,
    team: Option<&AgentTeam>,
    snapshot: Option<&OrchestrationSnapshot>,
    active_agent_id: &str,
) -> String {
    let matched = match_room_flow(room, snapshot);
    let mut lines = Vec::<String>::new();

    if let Some(flow) = &matched {
        let leader_display = flow
            .leader_id
            .as_deref()
            .map(|id| display_name(id, room, team))
            .unwrap_or_else(|| display_name(active_agent_id, room, team));
        let validation = if flow.final_validation.trim().is_empty() {
            String::new()
        } else {
            format!(", validação final: {}", flow.final_validation.trim())
        };
        lines.push(format!(
            "Flow ativo nesta thread: \"{}\" (líder: {}{})",
            flow.name, leader_display, validation
        ));
        if !flow.instructions.trim().is_empty() {
            lines.push(format!("Regras do flow: {}", clip_line(&flow.instructions, 220)));
        }
    } else if room.members.len() > 1 {
        let leader_display = display_name(active_agent_id, room, team);
        lines.push(format!(
            "Time ativo nesta thread ({} agentes, líder atual: {}):",
            room.members.len(),
            leader_display
        ));
    } else {
        let name = display_name(active_agent_id, room, team);
        let role = role_of(active_agent_id, team);
        if role.is_empty() {
            lines.push(format!("Agente ativo nesta thread: {} (id: {})", name, active_agent_id));
        } else {
            lines.push(format!(
                "Agente ativo nesta thread: {} (id: {}) — {}",
                name, active_agent_id, role
            ));
        }
        return lines.join("\n");
    }

    let leader_lower = matched
        .as_ref()
        .and_then(|f| f.leader_id.as_deref())
        .map(str::to_ascii_lowercase);

    lines.push(format!("Integrantes ({}):", room.members.len()));
    for member in &room.members {
        let id_lower = member.agent_id.to_ascii_lowercase();
        let name = display_name(&member.agent_id, room, team);
        let role = role_of(&member.agent_id, team);
        let is_leader = leader_lower.as_deref() == Some(id_lower.as_str());
        let is_self = id_lower.eq_ignore_ascii_case(active_agent_id);
        let layer = matched
            .as_ref()
            .and_then(|f| f.member_layers.get(&id_lower))
            .map(String::as_str);

        let mut tags = Vec::new();
        if is_leader {
            tags.push("líder");
        }
        if is_self {
            tags.push("você");
        }
        let tag_str = if tags.is_empty() {
            String::new()
        } else {
            format!(" [{}]", tags.join(", "))
        };
        let layer_str = layer
            .map(|l| format!(" (camada: {l})"))
            .unwrap_or_default();
        if role.is_empty() {
            lines.push(format!("- {name} (id: {}){tag_str}{layer_str}", member.agent_id));
        } else {
            lines.push(format!(
                "- {name} (id: {}){tag_str} — {role}{layer_str}",
                member.agent_id
            ));
        }
    }

    lines.join("\n")
}

/// Constrói o prompt do turno com consistência entre sessão nova, retomada (`--resume`) e reinício:
/// - Sempre ancora o flow/time ativo de forma compacta.
/// - Em `--resume`: envia apenas a âncora + eventuais falas recentes de outros agentes (economia de tokens).
/// - Em sessão nova/reiniciada: compacta histórico antigo em 1 linha por mensagem e mantém as últimas 6 íntegras.
pub(crate) fn delegated_prompt(locale: Locale, from: &str, request: &str, user_text: &str) -> String {
    i18n::format(locale, "ephemeral.delegatedPrompt", &[("from", from), ("request", request), ("userText", user_text)])
}

pub(crate) fn build_consistent_prompt(
    flow_anchor: &str,
    history: &[EphemeralMessage],
    active_agent_id: &str,
    user_label: &str,
    clean_text: &str,
    is_resuming: bool,
    needs_auto_title: bool,
) -> String {
    let mut prompt = String::new();

    if !flow_anchor.trim().is_empty() {
        prompt.push_str("[Contexto da thread]\n");
        prompt.push_str(flow_anchor.trim());
        prompt.push_str("\n\n");
    }

    if is_resuming {
        // Na retomada via --resume, a CLI já guarda a própria conversa; só sincronizamos falas recentes de colegas/delegações.
        let recent_others: Vec<&EphemeralMessage> = history
            .iter()
            .rev()
            .take(8)
            .filter(|m| {
                m.from_agent != "user" && !m.from_agent.eq_ignore_ascii_case(active_agent_id)
            })
            .take(RESUME_OTHER_AGENT_LIMIT)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if !recent_others.is_empty() {
            prompt.push_str("[Atualizações recentes de outros agentes na thread]\n");
            for msg in recent_others {
                prompt.push_str(&format!(
                    "- {}: {}\n",
                    msg.from_agent,
                    clip_line(&msg.text, DIGEST_LINE_MAX_CHARS)
                ));
            }
            prompt.push('\n');
        }
    } else if !history.is_empty() {
        if history.len() > RECENT_VERBATIM_LIMIT {
            let split = history.len() - RECENT_VERBATIM_LIMIT;
            prompt.push_str("[Resumo compacto do histórico anterior]\n");
            for msg in &history[..split] {
                let speaker = if msg.from_agent == "user" {
                    user_label
                } else {
                    &msg.from_agent
                };
                prompt.push_str(&format!(
                    "- {speaker}: {}\n",
                    clip_line(&msg.text, DIGEST_LINE_MAX_CHARS)
                ));
            }
            prompt.push('\n');
            prompt.push_str("[Mensagens recentes]\n");
            for msg in &history[split..] {
                let speaker = if msg.from_agent == "user" {
                    user_label
                } else {
                    &msg.from_agent
                };
                prompt.push_str(&format!("{speaker}: {}\n", msg.text));
            }
            prompt.push('\n');
        } else {
            prompt.push_str("[Histórico recente]\n");
            for msg in history {
                let speaker = if msg.from_agent == "user" {
                    user_label
                } else {
                    &msg.from_agent
                };
                prompt.push_str(&format!("{speaker}: {}\n", msg.text));
            }
            prompt.push('\n');
        }
    }

    prompt.push_str(&format!("{user_label}: {clean_text}"));
    if needs_auto_title {
        prompt.push_str(
            "\n\n[Instruction: On the very first line of your reply, output a concise 3-6 word title summarizing the topic wrapped in <thread_title>...</thread_title> in the same language as the user's message, then write your normal answer starting on the next line.]",
        );
    }
    prompt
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

fn role_of(agent_id: &str, team: Option<&AgentTeam>) -> String {
    team.and_then(|t| {
        Agent::from_stored(agent_id)
            .and_then(|a| t.profile(&a))
            .or_else(|| t.named(agent_id).and_then(|a| t.profile(&a)))
    })
    .map(|p| p.role.clone())
    .unwrap_or_default()
}

fn clip_line(text: &str, max_chars: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        return collapsed;
    }
    let mut out: String = collapsed.chars().take(max_chars).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::{build_consistent_prompt, build_flow_context_anchor, match_room_flow};
    use crate::agents::AgentRegistry;
    use crate::db::{
        EphemeralMember, EphemeralMessage, EphemeralRoom, Layer, OrchestrationSettings,
        OrchestrationSnapshot, Placement, Team as FlowTeam,
    };

    fn sample_snapshot() -> OrchestrationSnapshot {
        OrchestrationSnapshot {
            settings: OrchestrationSettings::default(),
            layers: vec![
                Layer {
                    id: "plan".into(),
                    name: "Planejamento".into(),
                    description: String::new(),
                    position: 0,
                    kind: "planejar".into(),
                    instructions: String::new(),
                },
                Layer {
                    id: "impl".into(),
                    name: "Implementação".into(),
                    description: String::new(),
                    position: 1,
                    kind: "implementar".into(),
                    instructions: String::new(),
                },
            ],
            teams: vec![FlowTeam {
                id: "sw".into(),
                name: "Software Engineer".into(),
                position: 0,
                leader_agent: Some("argo".into()),
                instructions: "Planejar antes de implementar.".into(),
                final_validation: "manual".into(),
                start_x: None,
                start_y: None,
                end_x: None,
                end_y: None,
                judge_full_flow: false,
            }],
            placements: vec![
                Placement {
                    agent_id: "argo".into(),
                    team_id: "sw".into(),
                    layer_id: "plan".into(),
                    instructions: String::new(),
                    max_instances: 1,
                    pos_x: 0.0,
                    pos_y: 0.0,
                    criteria: String::new(),
                    max_worktrees: None,
                },
                Placement {
                    agent_id: "flint".into(),
                    team_id: "sw".into(),
                    layer_id: "impl".into(),
                    instructions: String::new(),
                    max_instances: 1,
                    pos_x: 0.0,
                    pos_y: 0.0,
                    criteria: String::new(),
                    max_worktrees: None,
                },
            ],
            edges: Vec::new(),
            gateways: Vec::new(),
            task_stages: Vec::new(),
        }
    }

    #[test]
    fn matches_room_members_to_registered_flow_and_builds_anchor() {
        let dir = crate::test_dirs::temp_dir().join("vokia-ephemeral-ctx-test");
        let team = AgentRegistry::load(&dir).team().expect("team");
        let snapshot = sample_snapshot();
        let room = EphemeralRoom {
            id: "r1".into(),
            kind: "channel".into(),
            title: "Flow test".into(),
            project_id: None,
            members: vec![
                EphemeralMember {
                    project_id: None,
                    agent_id: "argo".into(),
                    agent_name: Some("Argo".into()),
                    avatar: None,
                },
                EphemeralMember {
                    project_id: None,
                    agent_id: "flint".into(),
                    agent_name: Some("Flint".into()),
                    avatar: None,
                },
            ],
            instructions: String::new(),
            auto_cleanup_hours: None,
            created_at: 0,
            last_activity_at: 0,
            is_temporary: false,
            provider_id: Some("claude".into()),
            model: None,
            reasoning_effort: None,
        };

        let matched = match_room_flow(&room, Some(&snapshot)).expect("matched flow");
        assert_eq!(matched.name, "Software Engineer");
        assert_eq!(matched.leader_id.as_deref(), Some("argo"));

        let anchor = build_flow_context_anchor(&room, Some(&team), Some(&snapshot), "argo");
        assert!(anchor.contains("Flow ativo nesta thread: \"Software Engineer\""));
        assert!(anchor.contains("Argo (id: argo) [líder, você]"));
        assert!(anchor.contains("Flint (id: flint)"));
        assert!(anchor.contains("camada: Implementação"));
    }

    #[test]
    fn compacts_old_history_on_fresh_turn_and_keeps_anchor_on_resume() {
        let history: Vec<EphemeralMessage> = (1..=8)
            .map(|i| EphemeralMessage {
                id: i,
                room_id: "r1".into(),
                from_agent: if i % 2 == 1 { "user".into() } else { "flint".into() },
                to_agent: "argo".into(),
                text: format!("Mensagem número {i}"),
                activity: None,
                usage: None,
                created_at: i,
            })
            .collect();

        let fresh = build_consistent_prompt(
            "Flow ativo nesta thread: \"Software Engineer\"",
            &history,
            "argo",
            "Usuário",
            "quem compoe esse flow?",
            false,
            false,
        );
        assert!(fresh.contains("[Contexto da thread]"));
        assert!(fresh.contains("[Resumo compacto do histórico anterior]"));
        assert!(fresh.contains("[Mensagens recentes]"));

        let resumed = build_consistent_prompt(
            "Flow ativo nesta thread: \"Software Engineer\"",
            &history,
            "argo",
            "Usuário",
            "e da onde tirou isso?",
            true,
            false,
        );
        assert!(resumed.contains("[Contexto da thread]"));
        assert!(resumed.contains("[Atualizações recentes de outros agentes na thread]"));
        assert!(!resumed.contains("[Resumo compacto do histórico anterior]"));
    }
}
