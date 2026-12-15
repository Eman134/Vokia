use std::fmt;
use std::io;

use crate::db::DbError;
use crate::i18n::{self, Locale};
use crate::mcp::RandomnessUnavailable;

use super::{format_size, ATTACHMENT_MAX_BYTES, BYTES_PER_MB};

#[derive(Debug, Clone, Copy)]
pub enum IoAction {
    CreateAttachmentsDir,
    ReadFile,
    CopyFile,
    WriteAttachment,
    CreateAttachmentDir,
    DeleteAttachmentDir,
    ReadMetadata,
    ReadAttachedImage,
}

impl IoAction {
    fn label(self, locale: Locale) -> &'static str {
        let key = match self {
            IoAction::CreateAttachmentsDir => "attachments.ioActions.createAttachmentsDir",
            IoAction::ReadFile => "attachments.ioActions.readFile",
            IoAction::CopyFile => "attachments.ioActions.copyFile",
            IoAction::WriteAttachment => "attachments.ioActions.writeAttachment",
            IoAction::CreateAttachmentDir => "attachments.ioActions.createAttachmentDir",
            IoAction::DeleteAttachmentDir => "attachments.ioActions.deleteAttachmentDir",
            IoAction::ReadMetadata => "attachments.ioActions.readMetadata",
            IoAction::ReadAttachedImage => "attachments.ioActions.readAttachedImage",
        };
        i18n::text(locale, key)
    }
}

#[derive(Debug)]
pub enum AttachmentError {
    TooLarge { name: String, size: u64 },
    TooMany { limit: usize },
    Empty(String),
    NotAFile(String),
    NotFound(String),
    OutsideAttachmentsDir(String),
    UnsupportedImage(String),
    Io(IoAction, String, io::Error),
    Randomness(RandomnessUnavailable),
    Db(DbError),
}

impl AttachmentError {
    /// Formata a mensagem de erro no idioma especificado.
    pub fn localized(&self, locale: Locale) -> String {
        match self {
            AttachmentError::TooLarge { name, size } => {
                let formatted_size = format_size(*size);
                let max_mb = (ATTACHMENT_MAX_BYTES / BYTES_PER_MB).to_string();
                i18n::format(
                    locale,
                    "attachments.errors.tooLarge",
                    &[("name", name), ("size", &formatted_size), ("maxMb", &max_mb)],
                )
            }
            AttachmentError::TooMany { limit } => {
                let limit_str = limit.to_string();
                i18n::format(locale, "attachments.errors.tooMany", &[("limit", &limit_str)])
            }
            AttachmentError::Empty(name) => {
                i18n::format(locale, "attachments.errors.empty", &[("name", name)])
            }
            AttachmentError::NotAFile(path) => {
                i18n::format(locale, "attachments.errors.notAFile", &[("path", path)])
            }
            AttachmentError::NotFound(id) => {
                i18n::format(locale, "attachments.errors.notFound", &[("id", id)])
            }
            AttachmentError::OutsideAttachmentsDir(path) => i18n::format(
                locale,
                "attachments.errors.outsideAttachmentsDir",
                &[("path", path)],
            ),
            AttachmentError::UnsupportedImage(path) => {
                i18n::format(locale, "attachments.errors.unsupportedImage", &[("path", path)])
            }
            AttachmentError::Io(action, path, error) => {
                let err_str = error.to_string();
                i18n::format(
                    locale,
                    "attachments.errors.ioFailed",
                    &[("action", action.label(locale)), ("path", path), ("error", &err_str)],
                )
            }
            AttachmentError::Randomness(error) => error.to_string(),
            AttachmentError::Db(error) => error.to_string(),
        }
    }
}

impl fmt::Display for AttachmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.localized(Locale::PtBr))
    }
}

impl std::error::Error for AttachmentError {}

impl From<DbError> for AttachmentError {
    fn from(error: DbError) -> Self {
        AttachmentError::Db(error)
    }
}

impl From<RandomnessUnavailable> for AttachmentError {
    fn from(error: RandomnessUnavailable) -> Self {
        AttachmentError::Randomness(error)
    }
}
