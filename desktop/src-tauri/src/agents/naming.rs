use super::model::{Agent, AgentProfile};
use super::validation::AVATAR_MAX_CHARS;

pub(super) const ACCENTS: &[(char, char)] = &[
    ('á', 'a'),
    ('à', 'a'),
    ('â', 'a'),
    ('ã', 'a'),
    ('ä', 'a'),
    ('é', 'e'),
    ('è', 'e'),
    ('ê', 'e'),
    ('ë', 'e'),
    ('í', 'i'),
    ('ì', 'i'),
    ('î', 'i'),
    ('ï', 'i'),
    ('ó', 'o'),
    ('ò', 'o'),
    ('ô', 'o'),
    ('õ', 'o'),
    ('ö', 'o'),
    ('ú', 'u'),
    ('ù', 'u'),
    ('û', 'u'),
    ('ü', 'u'),
    ('ç', 'c'),
    ('ñ', 'n'),
];

pub(super) fn lowercase(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

pub(super) fn fold_accent(c: char) -> char {
    ACCENTS
        .iter()
        .find(|(accented, _)| *accented == c)
        .map_or(c, |(_, base)| *base)
}

pub(super) fn is_name_letter(c: char) -> bool {
    let lower = lowercase(c);
    lower.is_ascii_alphabetic() || ACCENTS.iter().any(|(accented, _)| *accented == lower)
}

pub(super) fn is_name_char(c: char) -> bool {
    is_name_letter(c) || c.is_ascii_digit()
}

// Réplica é <base>-<n> com n ≥ 2; o id do usuário nunca usa essa forma (is_agent_id continua recusando o hífen).
pub(crate) fn replica_of(id: &str) -> Option<(&str, u32)> {
    let (base, number) = id.rsplit_once('-')?;
    let n: u32 = number.parse().ok()?;
    (n >= 2 && is_agent_id(base)).then_some((base, n))
}

pub(crate) fn is_agent_or_replica(candidate: &str, base: &Agent) -> bool {
    candidate == base.as_str()
        || replica_of(candidate).is_some_and(|(of, _)| of == base.as_str())
}

pub(crate) fn replica_id(base: &Agent, n: u32) -> Agent {
    Agent(format!("{}-{n}", base.as_str()))
}

pub(super) fn parse_agent_seq(id: &str) -> Option<u64> {
    let suffix = id.strip_prefix("agent")?;
    if suffix.is_empty() || !suffix.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    suffix.parse::<u64>().ok().filter(|&n| n >= 1)
}

pub(super) fn max_agent_seq(agents: &[AgentProfile]) -> u64 {
    agents
        .iter()
        .filter_map(|profile| parse_agent_seq(profile.id.as_str()))
        .max()
        .unwrap_or(0)
}

pub(super) fn allocate_agent_id(team: &[AgentProfile], next_seq: u64) -> (Agent, u64) {
    let mut seq = next_seq.max(max_agent_seq(team).saturating_add(1)).max(1);
    while team
        .iter()
        .any(|profile| profile.id.as_str() == format!("agent{seq}"))
    {
        seq = seq.saturating_add(1);
    }
    (Agent(format!("agent{seq}")), seq.saturating_add(1))
}

pub(super) fn is_agent_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

pub(super) fn is_avatar_id(avatar: &str) -> bool {
    let count = avatar.chars().count();
    (1..=AVATAR_MAX_CHARS).contains(&count)
        && avatar
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !avatar.starts_with('-')
        && !avatar.ends_with('-')
        && !avatar.contains("--")
}

// Id chega digitado pelo usuário ou pelo agente ("Lumen", " LÚMEN "); a forma gravada é sempre a chave do nome.
// Espaço interno continua inválido: "agente x" não vira outro agente por acidente.
pub(crate) fn canonical_agent_id(raw: &str) -> String {
    name_key(raw.trim())
}

pub fn name_key(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .map(fold_accent)
        .collect()
}

// Catálogo de avatares do app: espelha os ids de identities/avatarProfiles.ts.
pub(super) const AVATAR_IDS: [&str; 14] = [
    "lume",
    "ambar",
    "vesper",
    "quarzo",
    "onix",
    "selene",
    "ambar-ouro",
    "ambar-rubi",
    "ambar-rosa",
    "vesper-agua",
    "onix-negro",
    "selene-ouro",
    "ember",
    "advisor",
];

pub(super) fn free_avatar(team: &[AgentProfile]) -> Option<&'static str> {
    AVATAR_IDS
        .iter()
        .copied()
        .find(|avatar| team.iter().all(|profile| profile.avatar != *avatar))
}
