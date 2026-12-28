use std::fmt;
use std::time::SystemTimeError;

use serde::Serialize;

use crate::agents::AgentError;
use crate::attachments::AttachmentError;
use crate::claude::{ClaudeError, UsageLimit};
use crate::db::DbError;
use crate::i18n::{self, Locale};
use crate::projects::worktree::WorktreeError;
use crate::roles::RoleError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RequestOutcome {
    Started,
    Finished,
    Failed,
    Queued,
    Paused,
    Steered,
}

#[derive(Debug)]
pub enum FlowError {
    CliUnavailable(String),
    DatabaseUnavailable(String),
    Claude(ClaudeError),
    Emit(tauri::Error),
    CachePoisoned,
    Cache(String),
    QueuePoisoned,
    ArchivePoisoned,
    ArchivePath(tauri::Error),
    AttachmentsDir(AttachmentError),
    ArchiveIo(std::io::Error),
    ArchiveJson(serde_json::Error),
    Clock(SystemTimeError),
    History(DbError),
    ProjectFolder(String),
    DecisionsPoisoned,
    UnknownDecision,
    SessionStore(DbError),
    Settings(DbError),
    Orchestration(DbError),
    CardStart { item_id: String, source: DbError },
    PlanStage(String),
    VerificationFailed(String),
    Runs(DbError),
    Team(AgentError),
    Worktree(WorktreeError),
    Roles(RoleError),
    ProviderDisabled { provider: String, reason: String },
    InvalidAnswer(String),
    PlanApproval(String),
    // O usuário parou o turno; a mensagem já vem no idioma dele.
    Interrupted(String),
    Task(tauri::Error),
}

impl FlowError {
    pub fn display(&self, locale: Locale) -> String {
        match self {
            FlowError::CliUnavailable(reason) | FlowError::DatabaseUnavailable(reason) => {
                reason.clone()
            }
            FlowError::Claude(error) => error.display(locale),
            FlowError::Emit(error) => {
                i18n::format(locale, "flowError.emit", &[("error", &error.to_string())])
            }
            FlowError::CachePoisoned => i18n::text(locale, "flowError.cachePoisoned").to_string(),
            FlowError::Cache(reason) => reason.clone(),
            FlowError::QueuePoisoned => i18n::text(locale, "flowError.queuePoisoned").to_string(),
            FlowError::ArchivePoisoned => i18n::text(locale, "flowError.archivePoisoned").to_string(),
            FlowError::ArchivePath(error) => {
                i18n::format(locale, "flowError.archivePath", &[("error", &error.to_string())])
            }
            FlowError::AttachmentsDir(error) => {
                i18n::format(locale, "flowError.attachmentsDir", &[("error", &error.to_string())])
            }
            FlowError::ArchiveIo(error) => {
                i18n::format(locale, "flowError.archiveIo", &[("error", &error.to_string())])
            }
            FlowError::ArchiveJson(error) => {
                i18n::format(locale, "flowError.archiveJson", &[("error", &error.to_string())])
            }
            FlowError::Clock(error) => {
                i18n::format(locale, "flowError.clock", &[("error", &error.to_string())])
            }
            FlowError::History(error) => {
                i18n::format(locale, "flowError.history", &[("error", &error.display(locale))])
            }
            FlowError::ProjectFolder(reason) => reason.clone(),
            FlowError::DecisionsPoisoned => i18n::text(locale, "flowError.decisionsPoisoned").to_string(),
            FlowError::UnknownDecision => i18n::text(locale, "flowError.unknownDecision").to_string(),
            FlowError::SessionStore(error) => {
                i18n::format(locale, "flowError.sessionStore", &[("error", &error.display(locale))])
            }
            FlowError::Settings(error) => {
                i18n::format(locale, "flowError.settings", &[("error", &error.display(locale))])
            }
            FlowError::Orchestration(error) => {
                i18n::format(locale, "flowError.orchestration", &[("error", &error.display(locale))])
            }
            FlowError::CardStart { item_id, source } => i18n::format(
                locale,
                "flowError.cardStart",
                &[("id", item_id), ("source", &source.display(locale))],
            ),
            FlowError::PlanStage(reason) | FlowError::VerificationFailed(reason) => reason.clone(),
            FlowError::Runs(error) => {
                i18n::format(locale, "flowError.runs", &[("error", &error.display(locale))])
            }
            FlowError::Team(error) => error.display(locale),
            FlowError::Worktree(error) => error.to_string(),
            FlowError::Roles(error) => error.to_string(),
            FlowError::ProviderDisabled { provider, reason } => i18n::format(
                locale,
                "flowError.providerDisabled",
                &[("provider", provider), ("reason", reason)],
            ),
            FlowError::InvalidAnswer(reason) | FlowError::PlanApproval(reason) => reason.clone(),
            FlowError::Interrupted(message) => message.clone(),
            FlowError::Task(error) => {
                i18n::format(locale, "flowError.task", &[("error", &error.to_string())])
            }
        }
    }
}

impl fmt::Display for FlowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display(Locale::PtBr))
    }
}

impl FlowError {
    // O que a tela mostra: resumo na primeira linha e a saída técnica da CLI depois, para ficar recolhida.
    pub fn user_message_in(&self, locale: Locale) -> String {
        match self {
            FlowError::Claude(error) => error.user_message_in(locale),
            other => other.display(locale),
        }
    }

    pub fn usage_limit(&self) -> Option<UsageLimit> {
        match self {
            FlowError::Claude(error) => error.usage_limit(),
            _ => None,
        }
    }

    pub fn is_interrupted(&self) -> bool {
        matches!(self, FlowError::Interrupted(_))
    }

    pub fn is_limit(&self) -> bool {
        match self {
            FlowError::Claude(error) => error.is_limit(),
            _ => false,
        }
    }

    pub fn is_cli_failure(&self) -> bool {
        match self {
            FlowError::Claude(error) => !error.is_auth_or_billing(),
            _ => false,
        }
    }

    pub fn is_provider_disabled(&self) -> bool {
        match self {
            FlowError::ProviderDisabled { .. } => true,
            FlowError::Claude(error) => error.is_auth_or_billing(),
            _ => false,
        }
    }

    pub fn auth_or_billing(&self) -> Option<(Option<&str>, String)> {
        match self {
            FlowError::ProviderDisabled { provider, reason } => {
                Some((Some(provider.as_str()), reason.clone()))
            }
            FlowError::Claude(error) => error.auth_or_billing_reason(),
            _ => None,
        }
    }

    pub fn is_model_unavailable(&self) -> bool {
        match self {
            FlowError::Claude(error) => error.is_model_unavailable(),
            _ => false,
        }
    }
}

impl From<ClaudeError> for FlowError {
    fn from(error: ClaudeError) -> Self {
        FlowError::Claude(error)
    }
}

impl From<tauri::Error> for FlowError {
    fn from(error: tauri::Error) -> Self {
        FlowError::Emit(error)
    }
}

impl From<DbError> for FlowError {
    fn from(error: DbError) -> Self {
        FlowError::History(error)
    }
}
