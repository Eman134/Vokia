use std::fmt;
use std::path::PathBuf;

use crate::i18n::{self, Locale};

use super::layout::MAX_PATH_CHARS;
use super::setup_env::SETUP_TIMEOUT;

#[derive(Debug)]
pub enum WorktreeError {
    GitNotInstalled,
    GitExecFailed(String),
    GitNoResponse,
    InvalidCommitCount(String),
    NoBaseBranch,
    NameConflict(String),
    PathTooLong(String),
    Git(String),
    Io(String),
    SetupFailed { path: PathBuf, output: String },
    SetupTimedOut(PathBuf),
    UncommittedChanges(PathBuf),
    InvalidBranch(String),
    BranchExists(String),
    BranchNotFound(String),
    RefNotFound(String),
    CopyFailed(String),
}

impl WorktreeError {
    pub fn localized(&self, locale: Locale) -> String {
        match self {
            WorktreeError::GitNotInstalled => i18n::text(locale, "cardWorkspace.errors.gitNotInstalled").to_string(),
            WorktreeError::GitExecFailed(detail) => {
                i18n::format(locale, "cardWorkspace.errors.gitExecFailed", &[("detail", detail)])
            }
            WorktreeError::GitNoResponse => i18n::text(locale, "cardWorkspace.errors.gitNoResponse").to_string(),
            WorktreeError::InvalidCommitCount(detail) => {
                i18n::format(locale, "cardWorkspace.errors.gitInvalidCommitCount", &[("detail", detail)])
            }
            WorktreeError::NoBaseBranch => {
                i18n::text(locale, "cardWorkspace.errors.noBaseBranch").to_string()
            }
            WorktreeError::NameConflict(name) => {
                i18n::format(locale, "cardWorkspace.errors.nameConflict", &[("name", name)])
            }
            WorktreeError::PathTooLong(path) => {
                let max = MAX_PATH_CHARS.to_string();
                i18n::format(
                    locale,
                    "cardWorkspace.errors.pathTooLong",
                    &[("path", path), ("max", &max)],
                )
            }
            WorktreeError::Git(output) => {
                i18n::format(locale, "cardWorkspace.errors.gitRejected", &[("output", output)])
            }
            WorktreeError::Io(message) => i18n::format(
                locale,
                "cardWorkspace.errors.worktreesFolderIo",
                &[("message", message)],
            ),
            WorktreeError::SetupFailed { path, output } => {
                let path_str = path.display().to_string();
                i18n::format(
                    locale,
                    "cardWorkspace.errors.setupFailed",
                    &[("path", &path_str), ("output", output)],
                )
            }
            WorktreeError::SetupTimedOut(path) => {
                let seconds = SETUP_TIMEOUT.as_secs().to_string();
                let path_str = path.display().to_string();
                i18n::format(
                    locale,
                    "cardWorkspace.errors.setupTimedOut",
                    &[("seconds", &seconds), ("path", &path_str)],
                )
            }
            WorktreeError::UncommittedChanges(path) => {
                let path_str = path.display().to_string();
                i18n::format(
                    locale,
                    "cardWorkspace.errors.uncommittedChanges",
                    &[("path", &path_str)],
                )
            }
            WorktreeError::InvalidBranch(_)
            | WorktreeError::BranchExists(_)
            | WorktreeError::BranchNotFound(_)
            | WorktreeError::RefNotFound(_)
            | WorktreeError::CopyFailed(_) => self.catalog_message(locale).unwrap_or_default(),
        }
    }

    pub(super) fn catalog_message(&self, locale: Locale) -> Option<String> {
        let (key, var, value) = match self {
            WorktreeError::InvalidBranch(name) => ("invalidBranch", "branch", name),
            WorktreeError::BranchExists(name) => ("branchExists", "branch", name),
            WorktreeError::BranchNotFound(name) => ("branchNotFound", "branch", name),
            WorktreeError::RefNotFound(name) => ("refNotFound", "ref", name),
            WorktreeError::CopyFailed(detail) => ("copyFailed", "detail", detail),
            _ => return None,
        };
        Some(i18n::format(
            locale,
            &format!("cardWorkspace.errors.{key}"),
            &[(var, value.as_str())],
        ))
    }
}

impl fmt::Display for WorktreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.localized(Locale::PtBr))
    }
}
