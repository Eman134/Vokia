use std::fmt::{self, Display};

use crate::db::DbError;
use crate::i18n::{self, Locale};

use super::validation::{DESCRIPTION_MAX_CHARS, INSTRUCTIONS_MAX_CHARS, NAME_MAX_CHARS, NAME_MIN_CHARS, ROLE_MAX_CHARS, ROLE_MIN_CHARS, TITLE_MAX_CHARS};

#[derive(Debug)]
pub enum AgentError {
    InvalidName,
    ReservedName(String),
    NameInUse(String),
    InvalidRole,
    InvalidAvatar(String),
    AvatarInUse(String),
    UnknownCli(String),
    InvalidModel(String),
    InvalidReasoningEffort(String),
    InvalidCommand,
    ReservedCommandFlag(String),
    UnknownAgent(String),
    BuiltinLocked(String),
    BuiltinRequiresTools(String),
    LoadFailed(String),
    SaveFailed(String),
    PositionHeld(String),
    InstructionsTooLong,
    InvalidTitle,
    InvalidDescription,
    InvalidChatColor(String),
    InvalidNotificationMode(String),
    InvalidBackupMode(String),
    ProviderRequired,
    ModelTierRequired,
}

impl From<DbError> for AgentError {
    fn from(error: DbError) -> Self {
        match error {
            DbError::AgentHasPosition(message) => AgentError::PositionHeld(message),
            other => AgentError::SaveFailed(other.to_string()),
        }
    }
}

impl AgentError {
    pub fn display(&self, locale: Locale) -> String {
        match self {
            AgentError::InvalidName => i18n::format(
                locale,
                "agents.invalidName",
                &[("min", &NAME_MIN_CHARS.to_string()), ("max", &NAME_MAX_CHARS.to_string())],
            ),
            AgentError::ReservedName(name) => i18n::format(locale, "agents.reservedName", &[("name", name)]),
            AgentError::NameInUse(name) => i18n::format(locale, "agents.nameInUse", &[("name", name)]),
            AgentError::InvalidRole => i18n::format(
                locale,
                "agents.invalidRole",
                &[("min", &ROLE_MIN_CHARS.to_string()), ("max", &ROLE_MAX_CHARS.to_string())],
            ),
            AgentError::InvalidAvatar(id) => i18n::format(locale, "agents.invalidAvatar", &[("id", id)]),
            AgentError::AvatarInUse(name) => i18n::format(locale, "agents.avatarInUse", &[("name", name)]),
            AgentError::UnknownCli(cli) => i18n::format(locale, "agents.unknownCli", &[("cli", cli)]),
            AgentError::ProviderRequired => i18n::text(locale, "agents.providerRequired").to_string(),
            AgentError::ModelTierRequired => i18n::text(locale, "agents.modelTierRequired").to_string(),
            AgentError::InvalidModel(model) => i18n::format(locale, "agents.invalidModel", &[("model", model)]),
            AgentError::InvalidReasoningEffort(detail) => detail.clone(),
            AgentError::InvalidCommand => i18n::text(locale, "agents.invalidCommand").to_string(),
            AgentError::ReservedCommandFlag(flag) => {
                i18n::format(locale, "agents.reservedCommandFlag", &[("flag", flag)])
            }
            AgentError::UnknownAgent(id) => i18n::format(locale, "agents.unknownAgent", &[("id", id)]),
            AgentError::BuiltinLocked(name) => i18n::format(locale, "agents.builtinLocked", &[("name", name)]),
            AgentError::BuiltinRequiresTools(name) => {
                i18n::format(locale, "agents.builtinRequiresTools", &[("name", name)])
            }
            AgentError::InstructionsTooLong => i18n::format(
                locale,
                "agents.instructionsTooLong",
                &[("max", &INSTRUCTIONS_MAX_CHARS.to_string())],
            ),
            AgentError::InvalidTitle => i18n::format(
                locale,
                "agents.invalidTitle",
                &[("max", &TITLE_MAX_CHARS.to_string())],
            ),
            AgentError::InvalidDescription => i18n::format(
                locale,
                "agents.invalidDescription",
                &[("max", &DESCRIPTION_MAX_CHARS.to_string())],
            ),
            AgentError::InvalidChatColor(color) => {
                i18n::format(locale, "agents.invalidChatColor", &[("color", color)])
            }
            AgentError::InvalidNotificationMode(mode) => {
                i18n::format(locale, "agents.invalidNotificationMode", &[("mode", mode)])
            }
            AgentError::InvalidBackupMode(mode) => {
                i18n::format(locale, "agents.invalidBackupMode", &[("mode", mode)])
            }
            AgentError::PositionHeld(message)
            | AgentError::LoadFailed(message)
            | AgentError::SaveFailed(message) => message.clone(),
        }
    }
}

impl Display for AgentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display(Locale::PtBr))
    }
}
