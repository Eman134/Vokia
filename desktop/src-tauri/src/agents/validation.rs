use crate::orchestrator::fallback::{resolve_model_for_provider, LlmTarget};
use crate::providers::{
    validate_reasoning_effort, ModelTier, ProviderConfig,
    ProviderRegistry,
};

use super::catalog::RESERVED_IDS;
use super::error::AgentError;
use super::model::{Agent, AgentDraft, AgentProfile, VALID_BACKUP_MODES, VALID_NOTIFICATION_MODES};
use super::naming::{free_avatar, is_avatar_id, is_name_char, is_name_letter, name_key};

pub(super) const NAME_MIN_CHARS: usize = 2;
pub(super) const NAME_MAX_CHARS: usize = 20;
pub(crate) const ROLE_MIN_CHARS: usize = 2;
pub(crate) const ROLE_MAX_CHARS: usize = 40;
pub(super) const AVATAR_MAX_CHARS: usize = 32;
pub(super) const INSTRUCTIONS_MAX_CHARS: usize = 4000;
pub(super) const MODEL_MAX_CHARS: usize = 120;
pub(super) const TITLE_MAX_CHARS: usize = 80;
pub(super) const DESCRIPTION_MAX_CHARS: usize = 500;
pub(super) const CHAT_COLOR_MAX_CHARS: usize = 32;

// Comando igual ao padrão do provedor não acrescenta nada: vazio faz o agente seguir o comando do provedor atual.
pub(super) fn own_command(cli: &str, provider: Option<&ProviderConfig>, raw: &str) -> String {
    let trimmed = raw.trim();
    let default = provider.map_or_else(|| default_command_for(cli), |item| item.default_command.clone());
    if trimmed == default.trim() {
        String::new()
    } else {
        trimmed.to_string()
    }
}

pub(super) fn default_command_for(cli: &str) -> String {
    crate::providers::initial_presets()
        .into_iter()
        .find(|preset| preset.id == cli)
        .map_or_else(String::new, |preset| preset.default_command)
}

pub(super) fn validate_command(reserved: &[String], command: &str) -> Result<(), AgentError> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let Some(parts) = shlex::split(trimmed) else {
        return Err(AgentError::InvalidCommand);
    };
    if parts.is_empty() {
        return Err(AgentError::InvalidCommand);
    }
    for arg in parts {
        let flag_name = arg.split_once('=').map_or(arg.as_str(), |(name, _)| name);
        if reserved.iter().any(|flag| flag == flag_name) {
            return Err(AgentError::ReservedCommandFlag(flag_name.to_string()));
        }
    }
    Ok(())
}

// Agente que segue o LLM padrão pode não ter provedor próprio.
pub(super) fn own_provider(draft: &AgentDraft, providers: &ProviderRegistry) -> Result<Option<ProviderConfig>, AgentError> {
    let cli = draft.cli.trim();
    if cli.is_empty() {
        return Ok(None);
    }
    providers
        .get(cli)
        .map(Some)
        .map_err(|_| AgentError::UnknownCli(cli.to_string()))
}

// Fica fora de `validate`, que também lê o arquivo gravado: perfil antigo sem nível é completado, não recusado.
pub(super) fn require_tier(follows_primary: bool, tier: Option<ModelTier>) -> Result<(), AgentError> {
    if follows_primary && tier.is_none() {
        return Err(AgentError::ModelTierRequired);
    }
    Ok(())
}

pub(super) fn validate(
    draft: &AgentDraft,
    team: &[AgentProfile],
    id: &Agent,
    provider: Option<&ProviderConfig>,
) -> Result<AgentProfile, AgentError> {
    let name = validate_name(draft, team, id)?;
    let role = validate_role(draft)?;
    let avatar = validate_avatar(draft, team, id)?;
    let resolved_model = validate_model(draft, provider)?;
    let reserved = provider.map_or(&[][..], |item| item.reserved_flags.as_slice());
    validate_command(reserved, &draft.command)?;
    let reasoning_effort = validate_reasoning_effort(draft.reasoning_effort.as_deref())
        .map_err(AgentError::InvalidReasoningEffort)?;
    let title = normalize_optional_text(draft.title.as_deref(), TITLE_MAX_CHARS, false)
        .ok_or(AgentError::InvalidTitle)?;
    let description = normalize_optional_text(draft.description.as_deref(), DESCRIPTION_MAX_CHARS, true)
        .ok_or(AgentError::InvalidDescription)?;
    let chat_color = normalize_chat_color(draft.chat_color.as_deref())?;
    let extra_dirs = normalize_extra_dirs(&draft.extra_dirs);
    let notification_mode = validate_enum_opt(
        draft.notification_mode.as_deref(),
        &VALID_NOTIFICATION_MODES,
        AgentError::InvalidNotificationMode,
    )?;
    let backup_mode = validate_enum_opt(
        draft.backup_mode.as_deref(),
        &VALID_BACKUP_MODES,
        AgentError::InvalidBackupMode,
    )?;

    Ok(AgentProfile {
        id: id.clone(),
        name: name.to_string(),
        role: role.to_string(),
        role_id: draft.role_id.clone(),
        avatar: avatar.to_string(),
        cli: draft.cli.clone(),
        model: resolved_model,
        model_tier: draft.model_tier,
        reasoning_effort,
        follow_default_llm: draft.follow_default_llm,
        fallback: draft.fallback.clone(),
        economy_model: draft.economy_model.clone(),
        command: own_command(&draft.cli, provider, &draft.command),
        builtin: false,
        extra_instructions: String::new(),
        title,
        description,
        chat_color,
        extra_dirs,
        notification_mode,
        backup_mode,
    })
}

fn validate_name<'d>(draft: &'d AgentDraft, team: &[AgentProfile], id: &Agent) -> Result<&'d str, AgentError> {
    let name = draft.name.trim();
    let name_chars = name.chars().count();
    let name_is_valid = (NAME_MIN_CHARS..=NAME_MAX_CHARS).contains(&name_chars)
        && name.chars().next().is_some_and(is_name_letter)
        && name.chars().all(is_name_char);
    if !name_is_valid {
        return Err(AgentError::InvalidName);
    }
    let key = name_key(name);
    if RESERVED_IDS.contains(&key.as_str()) {
        return Err(AgentError::ReservedName(name.to_string()));
    }
    let clash = team.iter().find(|profile| &profile.id != id && name_key(&profile.name) == key);
    if let Some(profile) = clash {
        return Err(AgentError::NameInUse(profile.name.clone()));
    }
    Ok(name)
}

fn validate_role(draft: &AgentDraft) -> Result<&str, AgentError> {
    let role = draft.role.trim();
    let role_chars = role.chars().count();
    if (ROLE_MIN_CHARS..=ROLE_MAX_CHARS).contains(&role_chars) && !role.contains(['\n', '\r']) {
        Ok(role)
    } else {
        Err(AgentError::InvalidRole)
    }
}

// Com o catálogo esgotado, repetir avatar é tolerado: não há outro para escolher.
fn validate_avatar<'d>(draft: &'d AgentDraft, team: &[AgentProfile], id: &Agent) -> Result<&'d str, AgentError> {
    let avatar = draft.avatar.trim();
    if !is_avatar_id(avatar) {
        return Err(AgentError::InvalidAvatar(avatar.to_string()));
    }
    let avatar_owner = team.iter().find(|profile| &profile.id != id && profile.avatar == avatar);
    if let (Some(_), Some(profile)) = (free_avatar(team), avatar_owner) {
        return Err(AgentError::AvatarInUse(profile.name.clone()));
    }
    Ok(avatar)
}

// Sem provedor próprio o agente segue o LLM padrão escolhido pelo usuário; o app não escolhe por ele.
fn validate_model(draft: &AgentDraft, provider: Option<&ProviderConfig>) -> Result<String, AgentError> {
    let has_own_provider = !draft.cli.trim().is_empty();
    if !has_own_provider && !draft.follow_default_llm {
        return Err(AgentError::ProviderRequired);
    }
    let resolved_model = match (draft.model.trim(), draft.model_tier, provider) {
        ("", Some(tier), Some(provider)) => provider.tiers.get(tier).to_string(),
        (other, _, _) => other.to_string(),
    };
    if (has_own_provider || !resolved_model.is_empty()) && !is_model_id(&resolved_model) {
        return Err(AgentError::InvalidModel(resolved_model));
    }
    Ok(resolved_model)
}

// Mesmas regras do provedor principal; devolve o provedor para o chamador aplicar as restrições do agente.
pub(super) fn own_economy_model(
    target: Option<&LlmTarget>,
    providers: &ProviderRegistry,
) -> Result<Option<(LlmTarget, ProviderConfig)>, AgentError> {
    let Some(target) = target else {
        return Ok(None);
    };
    let cli = target.cli.trim();
    if cli.is_empty() {
        return Err(AgentError::ProviderRequired);
    }
    let provider = providers.get(cli).map_err(|_| AgentError::UnknownCli(cli.to_string()))?;
    let model = target.model.as_deref().map(str::trim).filter(|model| !model.is_empty());
    let resolved = resolve_model_for_provider(&provider, target.model_tier, model.unwrap_or_default());
    if !is_model_id(&resolved) {
        return Err(AgentError::InvalidModel(resolved));
    }
    let reasoning_effort = validate_reasoning_effort(target.reasoning_effort.as_deref())
        .map_err(AgentError::InvalidReasoningEffort)?;
    let normalized = LlmTarget {
        cli: cli.to_string(),
        model_tier: target.model_tier,
        model: model.map(str::to_string),
        reasoning_effort,
    };
    Ok(Some((normalized, provider)))
}

pub(super) fn is_model_id(model: &str) -> bool {
    (1..=MODEL_MAX_CHARS).contains(&model.chars().count()) && !model.contains(['\n', '\r'])
}

pub(super) fn normalize_optional_text(
    raw: Option<&str>,
    max_chars: usize,
    allow_newlines: bool,
) -> Option<Option<String>> {
    let Some(text) = raw else {
        return Some(None);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Some(None);
    }
    if (!allow_newlines && trimmed.contains(['\n', '\r'])) || trimmed.chars().count() > max_chars {
        return None;
    }
    Some(Some(trimmed.to_string()))
}

pub(super) fn normalize_chat_color(raw: Option<&str>) -> Result<Option<String>, AgentError> {
    let Some(text) = raw else {
        return Ok(None);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let valid = trimmed.chars().count() <= CHAT_COLOR_MAX_CHARS
        && trimmed
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !trimmed.starts_with('-')
        && !trimmed.ends_with('-');
    if !valid {
        return Err(AgentError::InvalidChatColor(trimmed.to_string()));
    }
    Ok(Some(trimmed.to_string()))
}

pub(super) fn normalize_extra_dirs(dirs: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for dir in dirs {
        let trimmed = dir.trim();
        if !trimmed.is_empty() && !out.iter().any(|existing| existing == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    out
}

pub(super) fn validate_enum_opt(
    raw: Option<&str>,
    allowed: &[&str],
    make_err: impl FnOnce(String) -> AgentError,
) -> Result<Option<String>, AgentError> {
    let Some(text) = raw else {
        return Ok(None);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if !allowed.contains(&trimmed) {
        return Err(make_err(trimmed.to_string()));
    }
    Ok(Some(trimmed.to_string()))
}
