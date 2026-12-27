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
    // O cadastro da tela de Agentes é o mesmo da equipe; o perfil do projeto só cobre quem não está nele.
    let sources = team_profile.or(project_profile.as_ref());
    let instructions = sources
        .map(|p| p.extra_instructions.clone())
        .unwrap_or_default();

    // Provedor e modelo saem da mesma fonte: o modelo de um perfil não existe na CLI de outro.
    // A sala só se impõe ao perfil quando fixou um modelo; o provedor sozinho é apenas o padrão dela.
    let room_fixed_model = is_room_primary && non_blank(room.model.as_deref()).is_some();
    let configured = sources
        .filter(|p| p.has_own_llm())
        .filter(|_| !room_fixed_model);
    let mut profile = match (configured, non_blank(room.provider_id.as_deref())) {
        (Some(profile), _) => profile.clone(),
        (None, provider) => {
            let base = sources.cloned();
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
/// Como rede de segurança, também recupera anúncios curtos de delegação em prosa
/// (ex.: "Vou delegar ao Scout ...") dirigidos a um único colega inequívoco.
pub(crate) fn extract_text_delegation(
    reply: &str,
    speaker_id: &str,
    team: Option<&Team>,
) -> (String, Option<(Agent, String)>) {
    let Some(team) = team else {
        return (reply.to_string(), None);
    };
    let speaker = Agent::from_stored(speaker_id).unwrap_or_else(Agent::ember);
    if let Some(delegation) = find_delegation(reply, &speaker, team) {
        let visible = without_delegation_lines(reply, &speaker, team);
        return (visible, Some(delegation));
    }
    if let Some(delegation) = find_prose_delegation(reply, &speaker, team) {
        return (reply.to_string(), Some(delegation));
    }
    (reply.to_string(), None)
}

const PROSE_DELEGATION_MAX_CHARS: usize = 600;

const PROSE_DELEGATION_CUES: &[&str] = &[
    "vou delegar",
    "estou delegando",
    "delegando ao",
    "delegando para",
    "vou encaminhar",
    "estou encaminhando",
    "encaminhando ao",
    "encaminhando para",
    "vou passar ao",
    "vou passar para",
    "vou pedir ao",
    "vou pedir para o",
    "vou pedir para a",
    "i'll delegate",
    "i will delegate",
    "i'm delegating",
    "delegating to",
    "i'll hand off",
    "i will hand off",
    "handing off to",
    "i'll route",
    "routing to",
    "i'll ask",
    "i will ask",
    "i'll pass this to",
];

const PROSE_REJECT_CUES: &[&str] = &[
    "não vou delegar",
    "nao vou delegar",
    "não delegarei",
    "nao delegarei",
    "sem delegar",
    "não vou encaminhar",
    "nao vou encaminhar",
    "quer que eu",
    "deseja que eu",
    "gostaria que eu",
    "posso delegar",
    "devo delegar",
    "won't delegate",
    "will not delegate",
    "not delegating",
    "don't delegate",
    "should i delegate",
    "would you like me to",
    "want me to delegate",
    "can i delegate",
];

fn find_prose_delegation(reply: &str, speaker: &Agent, team: &Team) -> Option<(Agent, String)> {
    let trimmed = reply.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > PROSE_DELEGATION_MAX_CHARS
        || trimmed.ends_with('?')
    {
        return None;
    }
    let lower = trimmed.to_lowercase();
    if PROSE_REJECT_CUES.iter().any(|cue| lower.contains(cue))
        || !PROSE_DELEGATION_CUES.iter().any(|cue| lower.contains(cue))
    {
        return None;
    }
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
        .filter(|w| !w.is_empty())
        .collect();
    let mut matched: Option<Agent> = None;
    for profile in team.profiles() {
        if profile.id == *speaker || profile.id == Agent::advisor() {
            continue;
        }
        let name_lower = profile.name.to_lowercase();
        let id_lower = profile.id.as_str().to_lowercase();
        if words.iter().any(|w| *w == name_lower || *w == id_lower) {
            if matched.is_some() {
                return None;
            }
            matched = Some(profile.id.clone());
        }
    }
    matched.map(|agent| (agent, trimmed.to_string()))
}

pub(crate) fn find_explicit_mention(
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
#[path = "../../tests/ephemeral_routing_tests.rs"]
mod tests;
