use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::path::Path;

use crate::i18n::{self, Locale};

use super::catalog::{AGENT_ID_RENAMES, INITIAL_AGENTS};
use super::error::AgentError;
use super::model::{Agent, AgentProfile};
use super::naming::name_key;
use super::registry::AgentsFile;
use super::team::BuiltinOverrides;

pub(super) const AGENTS_FILE: &str = "agents.json";
pub(super) const AGENTS_FILE_TMP: &str = "agents.json.tmp";
pub(super) const FILE_VERSION: u32 = 1;

pub(super) fn load_failed(file: &Path, detail: impl Display) -> AgentError {
    let file_str = file.display().to_string();
    let detail_str = detail.to_string();
    AgentError::LoadFailed(i18n::format(
        Locale::PtBr,
        "agents.loadFailed",
        &[("file", &file_str), ("detail", &detail_str)],
    ))
}

// Perfis do elenco inicial gravados com o id antigo passam ao nome novo; o resto fica como está.
pub(super) fn renamed_stored(profile: AgentProfile) -> AgentProfile {
    let Some((_, new_id)) = AGENT_ID_RENAMES
        .iter()
        .find(|(old_id, _)| *old_id == profile.id.as_str())
    else {
        return profile;
    };
    let Some((name, role_key, _)) = INITIAL_AGENTS
        .iter()
        .find(|(name, _, _)| name_key(name) == *new_id)
    else {
        return profile;
    };
    AgentProfile {
        id: Agent(new_id.to_string()),
        name: name.to_string(),
        role: i18n::text(Locale::default(), role_key).to_string(),
        ..profile
    }
}

pub(super) fn write_file(
    file: &Path,
    agents: &[AgentProfile],
    instructions: &BTreeMap<String, String>,
    overrides: &BuiltinOverrides,
    next_id: u64,
) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&AgentsFile {
        version: FILE_VERSION,
        agents: agents.to_vec(),
        instructions: instructions.clone(),
        roster_migrated: true,
        builtin_overrides: overrides.clone(),
        ember_override: None,
        next_id,
    })
    .map_err(|error| error.to_string())?;
    write_atomic(file, AGENTS_FILE_TMP, &text)
}

// Grava num arquivo temporário ao lado e troca pelo definitivo: uma queda no meio não deixa JSON pela metade.
pub(crate) fn write_atomic(file: &Path, tmp_name: &str, text: &str) -> Result<(), String> {
    let tmp = file.with_file_name(tmp_name);
    fs::write(&tmp, text).map_err(|error| error.to_string())?;
    fs::rename(&tmp, file).map_err(|error| error.to_string())
}
