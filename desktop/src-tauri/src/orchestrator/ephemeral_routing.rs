use crate::agents::{Agent, AgentProfile, Team};
use crate::db::{Db, EphemeralRoom};

use super::markers::{find_delegation, without_delegation_lines};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolvedMember {
    pub agent_id: String,
    pub agent_name: String,
    pub profile: AgentProfile,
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
    if room.is_direct_provider() {
        return resolve_direct_provider_member(room);
    }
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
    resolve_direct_provider_member(room)
}

pub(crate) fn resolve_direct_provider_member(room: &EphemeralRoom) -> ResolvedMember {
    let provider_id = non_blank(room.provider_id.as_deref()).unwrap_or_else(|| "claude".to_string());
    let model = non_blank(room.model.as_deref()).unwrap_or_default();
    let mut profile = AgentProfile::for_thread(&provider_id, &provider_id, &model);
    profile.reasoning_effort = non_blank(room.reasoning_effort.as_deref());
    ResolvedMember {
        agent_id: provider_id.clone(),
        agent_name: provider_id,
        profile,
    }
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

    let is_room_primary = room
        .members
        .first()
        .is_some_and(|m| m.agent_id.eq_ignore_ascii_case(&canonical_id));
    let project_profile = db.and_then(|db| {
        let pid = room_member.and_then(|m| m.project_id).or(room.project_id)?;
        db.read_project_agent(pid, &canonical_id).ok().flatten()
    });
    let instructions = project_profile
        .as_ref()
        .into_iter()
        .chain(team_profile)
        .map(|p| p.extra_instructions.as_str())
        .find(|text| !text.trim().is_empty())
        .unwrap_or_default()
        .to_string();

    // Provedor e modelo saem da mesma fonte: o modelo de um perfil não existe na CLI de outro.
    // A sala só se impõe ao perfil quando fixou um modelo; o provedor sozinho é apenas o padrão dela.
    let room_fixed_model = is_room_primary && non_blank(room.model.as_deref()).is_some();
    let configured = project_profile
        .as_ref()
        .into_iter()
        .chain(team_profile)
        .find(|p| p.has_own_llm())
        .filter(|_| !room_fixed_model);
    let mut profile = match (configured, non_blank(room.provider_id.as_deref())) {
        (Some(profile), _) => profile.clone(),
        (None, provider) => {
            let base = project_profile.as_ref().or(team_profile).cloned();
            let provider = provider.unwrap_or_default();
            let model = non_blank(room.model.as_deref()).unwrap_or_default();
            match base {
                Some(base) if !provider.is_empty() => {
                    let mut p = base.running_on(&provider, &model);
                    p.reasoning_effort = non_blank(room.reasoning_effort.as_deref());
                    p
                }
                Some(base) => base,
                None => {
                    let mut p = AgentProfile::for_thread(&canonical_id, &provider, &model);
                    p.reasoning_effort = non_blank(room.reasoning_effort.as_deref());
                    p
                }
            }
        }
    };
    profile.extra_instructions = instructions;

    let agent_name = room_member
        .and_then(|m| m.agent_name.clone())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| team_profile.map(|p| p.name.clone()))
        .unwrap_or_else(|| canonical_id.clone());

    ResolvedMember {
        agent_id: canonical_id,
        agent_name,
        profile,
    }
}

/// Lista os colegas disponíveis para delegação contextual (outros membros da sala ou todos os agentes se coordenador).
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

/// Extrai delegação em texto (`@Nome: pedido`) quando o provedor não chamou a tool MCP `delegate`,
/// devolvendo o texto visível limpo e o alvo + pedido da delegação.
pub(crate) fn extract_text_delegation(
    reply: &str,
    speaker_id: &str,
    team: Option<&Team>,
) -> (String, Option<(Agent, String)>) {
    let Some(team) = team else {
        return (reply.to_string(), None);
    };
    let speaker = Agent::from_stored(speaker_id).unwrap_or_else(Agent::ember);
    let delegation = find_delegation(reply, &speaker, team);
    if delegation.is_none() {
        return (reply.to_string(), None);
    }
    let visible = without_delegation_lines(reply, &speaker, team);
    (visible, delegation)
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

fn non_blank(value: Option<&str>) -> Option<String> {
    value.filter(|s| !s.trim().is_empty()).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::{build_roster_summary, pick_initial_member};
    use crate::agents::{AgentRegistry, Team};
    use crate::db::{Db, EphemeralMember, EphemeralRoom, NewProject};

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
            reasoning_effort: None,
        }
    }

    fn default_team() -> Team {
        let dir = crate::test_dirs::temp_dir().join("vokia-ephemeral-routing-test");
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

    #[test]
    fn extracts_text_delegation_and_strips_line() {
        let team = default_team();
        let reply = "Vou pedir ao @Scout para levantar tudo.\n\n@Scout: Liste todos os comandos da CLI do Vokia.";
        let (visible, delegation) = super::extract_text_delegation(reply, "ember", Some(&team));
        let (target, req) = delegation.expect("should detect @Scout delegation");
        assert_eq!(target.as_str(), "scout");
        assert_eq!(req, "Liste todos os comandos da CLI do Vokia.");
        assert_eq!(visible.trim(), "Vou pedir ao @Scout para levantar tudo.");
    }

    #[test]
    fn never_pairs_the_room_default_provider_with_the_agent_model() {
        let team = default_team();
        let mut ember = team.named("ember").and_then(|a| team.profile(&a)).expect("ember").clone();
        ember.cli = "antigravity".into();
        ember.model = "gemini-project".into();
        let dir = crate::test_dirs::temp_dir().join(format!("vokia-ephemeral-routing-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let db = Db::open(&dir).expect("db");
        let project = db
            .insert_project(&NewProject {
                name: "Vokia",
                symbol: "V",
                description: "",
                path: dir.to_str().expect("utf-8"),
                origin_kind: "local",
                origin_repo: None,
            })
            .expect("project");
        db.seed_project_agents_if_empty(project.id, &[ember]).expect("agent");
        let mut room = sample_room(vec![EphemeralMember {
            project_id: None,
            agent_id: "ember".into(),
            agent_name: None,
            avatar: None,
        }]);
        room.project_id = Some(project.id);

        let resolved = pick_initial_member(&room, "oi", Some(&team), Some(&db));

        assert_eq!(resolved.profile.cli, "antigravity");
        assert_eq!(resolved.profile.model, "gemini-project");
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_the_model_pinned_in_the_room() {
        let team = default_team();
        let mut room = sample_room(vec![EphemeralMember {
            project_id: None,
            agent_id: "ember".into(),
            agent_name: None,
            avatar: None,
        }]);
        room.provider_id = Some("antigravity".into());
        room.model = Some("gemini-pinned".into());

        let resolved = pick_initial_member(&room, "oi", Some(&team), None);

        assert_eq!(resolved.profile.cli, "antigravity");
        assert_eq!(resolved.profile.model, "gemini-pinned");
    }

    #[test]
    fn direct_provider_room_ignores_agent_mentions_and_preserves_model_and_effort() {
        let team = default_team();
        let mut room = sample_room(Vec::new());
        room.provider_id = Some("claude".into());
        room.model = Some("opus".into());
        room.reasoning_effort = Some("medium".into());

        let resolved = pick_initial_member(&room, "@Argo revisa esse arquivo", Some(&team), None);

        assert_eq!(resolved.agent_id, "claude");
        assert_eq!(resolved.profile.cli, "claude");
        assert_eq!(resolved.profile.model, "opus");
        assert_eq!(resolved.profile.reasoning_effort.as_deref(), Some("medium"));
        assert!(!resolved.profile.follow_default_llm);
    }
}
