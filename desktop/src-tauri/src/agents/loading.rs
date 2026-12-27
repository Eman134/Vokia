use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::i18n::{self, Locale};

use super::catalog::{initial_agents, initial_tier, EMBER};
use super::error::AgentError;
use super::model::{Agent, AgentDraft, AgentProfile};
use super::naming::{free_avatar, is_agent_id, max_agent_seq};
use super::registry::{AgentsFile, Stored};
use super::storage::{load_failed, renamed_stored, write_file, FILE_VERSION};
use super::team::{team_of, BuiltinOverrides};
use super::validation::{own_command, validate};

const FIRST_AGENT_SEQ: u64 = 1;
const QUARANTINE_PREFIX: &str = "agents.json.invalido-";

// Agentes que entraram no elenco depois das primeiras versões; arquivo antigo os recebe uma vez.
const LATER_ROSTER: [(fn() -> Agent, &str, &str, &str); 2] = [
    (Agent::argo, "Argo", "agents.catalog.roles.techLead", "quarzo"),
    (Agent::lumen, "Lumen", "agents.catalog.roles.frontend", "lume"),
];

// Time ilegível não pode impedir o app de abrir: o arquivo vai para quarentena, ao lado, e o elenco inicial assume.
pub(super) fn load_or_recover(dir: &Path, file: &Path) -> Result<Stored, AgentError> {
    let error = match read_or_seed(dir, file) {
        Ok(stored) => return Ok(stored),
        Err(error) => error,
    };
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
    let quarantine = file.with_file_name(format!("{QUARANTINE_PREFIX}{secs}"));
    if fs::rename(file, &quarantine).is_err() {
        return Err(error);
    }
    crate::diagnostics::log_warn!(
        "{}",
        i18n::format(
            Locale::default(),
            "agents.quarantined",
            &[("detail", &error.to_string()), ("quarantine", &quarantine.display().to_string())],
        )
    );
    seed(dir, file)
}

fn read_or_seed(dir: &Path, file: &Path) -> Result<Stored, AgentError> {
    if !file.exists() {
        return seed(dir, file);
    }
    let text = fs::read_to_string(file).map_err(|error| load_failed(file, error))?;
    let parsed: AgentsFile = serde_json::from_str(&text).map_err(|error| load_failed(file, error))?;
    if parsed.version != FILE_VERSION {
        let version_str = parsed.version.to_string();
        return Err(load_failed(
            file,
            i18n::format(Locale::PtBr, "agents.unknownVersion", &[("version", &version_str)]),
        ));
    }
    let mut overrides = parsed.builtin_overrides.clone();
    if let Some(legacy) = parsed.ember_override.clone() {
        overrides.entry(EMBER.to_string()).or_insert(legacy);
    }
    let stored_ids = parsed.agents.iter().map(|stored| stored.id.as_str().to_string()).collect();
    let mut loader = StoredLoader { file, overrides, stored_ids, loaded: Vec::new(), rewrite: false };
    for stored in parsed.agents {
        loader.load_profile(stored)?;
    }
    if !parsed.roster_migrated {
        loader.add_later_roster();
    }
    let StoredLoader { overrides, loaded, rewrite, .. } = loader;
    let next_id = parsed.next_id.max(max_agent_seq(&loaded).saturating_add(1)).max(FIRST_AGENT_SEQ);
    if rewrite {
        write_file(file, &loaded, &parsed.instructions, &overrides, next_id)
            .map_err(|detail| load_failed(file, detail))?;
    }
    Ok(Stored { agents: loaded, instructions: parsed.instructions, builtin_overrides: overrides, next_id })
}

fn seed(dir: &Path, file: &Path) -> Result<Stored, AgentError> {
    let seeds = initial_agents(Locale::default());
    let instructions = BTreeMap::new();
    fs::create_dir_all(dir).map_err(|error| load_failed(file, error))?;
    write_file(file, &seeds, &instructions, &BuiltinOverrides::new(), FIRST_AGENT_SEQ)
        .map_err(|detail| load_failed(file, detail))?;
    Ok(Stored {
        agents: seeds,
        instructions,
        builtin_overrides: BuiltinOverrides::new(),
        next_id: FIRST_AGENT_SEQ,
    })
}

// Valida cada perfil gravado contra os já carregados; correções automáticas marcam o arquivo para regravar.
struct StoredLoader<'a> {
    file: &'a Path,
    overrides: BuiltinOverrides,
    stored_ids: BTreeSet<String>,
    loaded: Vec<AgentProfile>,
    rewrite: bool,
}

impl StoredLoader<'_> {
    fn load_profile(&mut self, stored: AgentProfile) -> Result<(), AgentError> {
        let profile = renamed_stored(stored.clone());
        if profile.id != stored.id && self.id_taken(&profile.id) {
            crate::diagnostics::log_warn!(
                "{}",
                i18n::format(
                    Locale::default(),
                    "agents.legacyIdSkipped",
                    &[("old", stored.id.as_str()), ("new", profile.id.as_str())],
                )
            );
            self.rewrite = true;
            return Ok(());
        }
        self.rewrite |= profile.id != stored.id;
        let command = own_command(&profile.cli, None, &profile.command);
        self.rewrite |= command != profile.command;
        let mut draft = AgentDraft::from_profile(&profile, command);
        let team = team_of(&self.loaded, &self.overrides, Locale::default());
        // Avatar repetido já gravado não derruba o carregamento: o segundo recebe o próximo livre.
        if team.iter().any(|other| other.avatar == draft.avatar) {
            let free = free_avatar(&team).ok_or_else(|| {
                load_failed(
                    self.file,
                    i18n::format(Locale::PtBr, "agents.noFreeAvatar", &[("name", &profile.name)]),
                )
            })?;
            crate::diagnostics::log_warn!(
                "{}",
                i18n::format(
                    Locale::default(),
                    "agents.avatarReassigned",
                    &[("avatar", &draft.avatar), ("name", &profile.name), ("free", free)],
                )
            );
            draft.avatar = free.to_string();
            self.rewrite = true;
        }
        if !is_agent_id(profile.id.as_str()) {
            return Err(load_failed(
                self.file,
                i18n::format(Locale::PtBr, "agents.invalidId", &[("id", profile.id.as_str())]),
            ));
        }
        if self.loaded.iter().any(|other| other.id == profile.id) {
            return Err(load_failed(
                self.file,
                i18n::format(Locale::PtBr, "agents.duplicateId", &[("id", profile.id.as_str())]),
            ));
        }
        let validated = validate(&draft, &team, &profile.id, None).map_err(|error| load_failed(self.file, error))?;
        self.loaded.push(validated);
        Ok(())
    }

    // Id de destino de uma renomeação que outro perfil do arquivo já usa (ou já carregou) pertence a esse perfil.
    fn id_taken(&self, id: &Agent) -> bool {
        self.stored_ids.contains(id.as_str()) || self.loaded.iter().any(|other| other.id == *id)
    }

    fn add_later_roster(&mut self) {
        for (id, name, role_key, default_avatar) in LATER_ROSTER {
            let id = id();
            if self.loaded.iter().any(|profile| profile.id == id) {
                continue;
            }
            let team = team_of(&self.loaded, &self.overrides, Locale::default());
            let avatar = if team.iter().any(|other| other.avatar == default_avatar) {
                match free_avatar(&team) {
                    Some(free) => free.to_string(),
                    None => continue,
                }
            } else {
                default_avatar.to_string()
            };
            let tier = initial_tier(&id);
            self.loaded.push(AgentProfile::roster_member(
                id,
                name,
                i18n::text(Locale::default(), role_key),
                avatar,
                tier,
            ));
        }
        self.rewrite = true;
    }
}
