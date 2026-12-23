use crate::agents::{Agent, Team};
use crate::db::{Db, EphemeralRoom};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolvedMember {
    pub agent_id: String,
    pub agent_name: String,
    pub role: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub instructions: String,
}

/// Escolhe o agente inicial do turno:
/// 1. Se o usuário mencionou explicitamente `@Nome` na mensagem, roteia direto para esse agente.
/// 2. Senão, se houver coordenador (`ember`) na sala, começa por ele para avaliar contexto e decidir delegações.
/// 3. Senão, usa o primeiro membro configurado ou fallback para o provedor da sala.
pub(crate) fn pick_initial_member(
    room: &EphemeralRoom,
    user_text: &str,
    team: Option<&Team>,
    db: Option<&Db>,
) -> ResolvedMember {
    if let Some(mentioned) = find_explicit_mention(user_text, room, team) {
        return resolve_member(&mentioned, room, team, db);
    }
    if let Some(ember) = room
        .members
        .iter()
        .find(|m| m.agent_id.eq_ignore_ascii_case("ember"))
    {
        return resolve_member(&ember.agent_id, room, team, db);
    }
    if let Some(first) = room.members.first() {
        return resolve_member(&first.agent_id, room, team, db);
    }
    let fallback_id = room
        .provider_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "ember".to_string());
    resolve_member(&fallback_id, room, team, db)
}

pub(crate) fn resolve_member(
    agent_id_or_name: &str,
    room: &EphemeralRoom,
    team: Option<&Team>,
    db: Option<&Db>,
) -> ResolvedMember {
    let team_profile = team.and_then(|t| {
        t.named(agent_id_or_name)
            .and_then(|a| t.profile(&a))
            .or_else(|| {
                Agent::from_stored(agent_id_or_name).and_then(|a| t.profile(&a))
            })
    });
    let canonical_id = team_profile
        .map(|p| p.id.as_str().to_string())
        .unwrap_or_else(|| agent_id_or_name.to_string());

    let room_member = room
        .members
        .iter()
        .find(|m| m.agent_id.eq_ignore_ascii_case(&canonical_id));

    let mut provider_id = room
        .provider_id
        .clone()
        .filter(|s| !s.trim().is_empty());
    let mut model = room.model.clone().filter(|s| !s.trim().is_empty());
    let mut instructions = team_profile
        .map(|p| p.extra_instructions.clone())
        .unwrap_or_default();

    // Para agentes delegados (ou quando a sala não fixou modelo), respeita o perfil do agente.
    let is_room_primary = room
        .members
        .first()
        .is_some_and(|m| m.agent_id.eq_ignore_ascii_case(&canonical_id));
    if !is_room_primary {
        if let Some(p) = team_profile {
            if !p.cli.trim().is_empty() {
                provider_id = Some(p.cli.clone());
            }
            if !p.model.trim().is_empty() {
                model = Some(p.model.clone());
            }
        }
    }

    if let Some(db) = db {
        let pid = room_member.and_then(|m| m.project_id).or(room.project_id);
        if let Some(pid) = pid {
            if let Ok(Some(profile)) = db.read_project_agent(pid, &canonical_id) {
                if (provider_id.is_none() || !is_room_primary) && !profile.cli.trim().is_empty() {
                    provider_id = Some(profile.cli);
                }
                if (model.is_none() || !is_room_primary) && !profile.model.trim().is_empty() {
                    model = Some(profile.model);
                }
                if !profile.extra_instructions.trim().is_empty() {
                    instructions = profile.extra_instructions;
                }
            }
        }
    }

    if provider_id.is_none() {
        provider_id = team_profile
            .map(|p| p.cli.clone())
            .filter(|s| !s.trim().is_empty());
    }
    if model.is_none() {
        model = team_profile
            .map(|p| p.model.clone())
            .filter(|s| !s.trim().is_empty());
    }

    let agent_name = room_member
        .and_then(|m| m.agent_name.clone())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| team_profile.map(|p| p.name.clone()))
        .unwrap_or_else(|| canonical_id.clone());
    let role = team_profile.map(|p| p.role.clone()).unwrap_or_default();

    ResolvedMember {
        agent_id: canonical_id,
        agent_name,
        role,
        provider_id,
        model,
        instructions,
    }
}

/// Lista os colegas disponíveis para delegação contextual (outros membros da sala ou time completo se coordenador).
pub(crate) fn build_roster_summary(
    room: &EphemeralRoom,
    team: Option<&Team>,
    active_agent_id: &str,
) -> Option<String> {
    let mut lines = Vec::<String>::new();
    let is_coordinator = active_agent_id.eq_ignore_ascii_case("ember");

    if room.members.len() > 1 {
        for member in &room.members {
            if member.agent_id.eq_ignore_ascii_case(active_agent_id) {
                continue;
            }
            let profile = team.and_then(|t| {
                Agent::from_stored(&member.agent_id).and_then(|a| t.profile(&a))
            });
            let name = member
                .agent_name
                .as_deref()
                .or_else(|| profile.map(|p| p.name.as_str()))
                .unwrap_or(&member.agent_id);
            let role = profile.map(|p| p.role.as_str()).unwrap_or("");
            if role.is_empty() {
                lines.push(format!("- {} (id: {})", name, member.agent_id));
            } else {
                lines.push(format!("- {} (id: {}): {}", name, member.agent_id, role));
            }
        }
    } else if is_coordinator {
        if let Some(team) = team {
            for profile in team.profiles() {
                if profile.id.as_str().eq_ignore_ascii_case(active_agent_id)
                    || profile.id == Agent::advisor()
                {
                    continue;
                }
                lines.push(format!(
                    "- {} (id: {}): {}",
                    profile.name,
                    profile.id.as_str(),
                    profile.role
                ));
            }
        }
    }

    if lines.is_empty() {
        return None;
    }
    Some(lines.join("\n"))
}

fn find_explicit_mention(
    text: &str,
    room: &EphemeralRoom,
    team: Option<&Team>,
) -> Option<String> {
    for raw in text.split_whitespace() {
        let Some(after_at) = raw.strip_prefix('@') else {
            continue;
        };
        let token = after_at.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');
        if token.is_empty() {
            continue;
        }
        if let Some(member) = room.members.iter().find(|m| {
            m.agent_id.eq_ignore_ascii_case(token)
                || m.agent_name
                    .as_deref()
                    .is_some_and(|n| n.eq_ignore_ascii_case(token))
        }) {
            return Some(member.agent_id.clone());
        }
        if let Some(agent) = team.and_then(|t| t.named(token)) {
            return Some(agent.as_str().to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{build_roster_summary, pick_initial_member};
    use crate::agents::{AgentRegistry, Team};
    use crate::db::{EphemeralMember, EphemeralRoom};

    fn sample_room(members: Vec<EphemeralMember>) -> EphemeralRoom {
        EphemeralRoom {
            id: "r1".into(),
            kind: "channel".into(),
            title: "Test".into(),
            project_id: None,
            members,
            instructions: String::new(),
            auto_cleanup_hours: None,
            created_at: 0,
            last_activity_at: 0,
            is_temporary: false,
            provider_id: Some("claude".into()),
            model: None,
        }
    }

    fn default_team() -> Team {
        let dir = std::env::temp_dir().join("vokia-ephemeral-routing-test");
        AgentRegistry::load(&dir).team().expect("team")
    }

    #[test]
    fn routes_to_explicit_mention_before_coordinator() {
        let team = default_team();
        let room = sample_room(vec![
            EphemeralMember {
                project_id: None,
                agent_id: "ember".into(),
                agent_name: Some("Ember".into()),
                avatar: None,
            },
            EphemeralMember {
                project_id: None,
                agent_id: "argo".into(),
                agent_name: Some("Argo".into()),
                avatar: None,
            },
        ]);
        let chosen = pick_initial_member(&room, "@Argo revisa esse módulo", Some(&team), None);
        assert_eq!(chosen.agent_id, "argo");
    }

    #[test]
    fn picks_coordinator_when_no_mention_and_builds_roster() {
        let team = default_team();
        let room = sample_room(vec![
            EphemeralMember {
                project_id: None,
                agent_id: "argo".into(),
                agent_name: Some("Argo".into()),
                avatar: None,
            },
            EphemeralMember {
                project_id: None,
                agent_id: "ember".into(),
                agent_name: Some("Ember".into()),
                avatar: None,
            },
        ]);
        let chosen = pick_initial_member(&room, "planeja a refatoração", Some(&team), None);
        assert_eq!(chosen.agent_id, "ember");

        let roster = build_roster_summary(&room, Some(&team), "ember").expect("roster");
        assert!(roster.contains("Argo"));
        assert!(!roster.contains("id: ember"));
    }
}
