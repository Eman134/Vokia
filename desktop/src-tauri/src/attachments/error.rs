use std::fmt;
use std::io;

use crate::db::DbError;
use crate::i18n::{tr, Locale};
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
        match self {
            IoAction::CreateAttachmentsDir => {
                tr(locale, "criar a pasta de anexos", "create attachments folder")
            }
            IoAction::ReadFile => tr(locale, "ler o arquivo", "read file"),
            IoAction::CopyFile => tr(locale, "copiar o arquivo", "copy file"),
            IoAction::WriteAttachment => tr(locale, "gravar o anexo", "write attachment"),
            IoAction::CreateAttachmentDir => {
                tr(locale, "criar a pasta do anexo", "create attachment folder")
            }
            IoAction::DeleteAttachmentDir => {
                tr(locale, "apagar a pasta do anexo", "delete attachment folder")
            }
            IoAction::ReadMetadata => {
                tr(locale, "ler metadados do anexo", "read attachment metadata")
            }
            IoAction::ReadAttachedImage => {
                tr(locale, "ler a imagem anexada", "read attached image")
            }
        }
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
        if locale == Locale::PtBr {
            return self.to_string();
        }
        match self {
            AttachmentError::TooLarge { name, size } => format!(
                "The file \"{name}\" is {} and exceeds the {} MB limit per attachment.",
                format_size(*size),
                ATTACHMENT_MAX_BYTES / BYTES_PER_MB
            ),
            AttachmentError::TooMany { limit } => {
                format!("You can only send up to {limit} attachments per message.")
            }
            AttachmentError::Empty(name) => format!("The file \"{name}\" is empty."),
            AttachmentError::NotAFile(path) => {
                format!("\"{path}\" does not exist or is not a file.")
            }
            AttachmentError::NotFound(id) => {
                format!("Attachment {id} does not exist in this project.")
            }
            AttachmentError::OutsideAttachmentsDir(path) => {
                format!("The path \"{path}\" is outside Vokia's attachments directory.")
            }
            AttachmentError::UnsupportedImage(path) => {
                format!("The file \"{path}\" is not a supported image for preview.")
            }
            AttachmentError::Io(action, path, error) => {
                format!(
                    "{} {} ({path}): {error}",
                    tr(locale, "Falha ao", "Failed to"),
                    action.label(locale),
                )
            }
            AttachmentError::Randomness(error) => error.to_string(),
            AttachmentError::Db(error) => error.to_string(),
        }
    }
}

impl fmt::Display for AttachmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttachmentError::TooLarge { name, size } => write!(
                f,
                "O arquivo \"{name}\" tem {} e passa do limite de {} MB por anexo.",
                format_size(*size),
                ATTACHMENT_MAX_BYTES / BYTES_PER_MB
            ),
            AttachmentError::TooMany { limit } => {
                write!(f, "Só é possível enviar até {limit} anexos por mensagem.")
            }
            AttachmentError::Empty(name) => write!(f, "O arquivo \"{name}\" está vazio."),
            AttachmentError::NotAFile(path) => {
                write!(f, "\"{path}\" não existe ou não é um arquivo.")
            }
            AttachmentError::NotFound(id) => write!(f, "O anexo {id} não existe neste projeto."),
            AttachmentError::OutsideAttachmentsDir(path) => write!(
                f,
                "O caminho \"{path}\" não pertence à pasta de anexos do Vokia."
            ),
            AttachmentError::UnsupportedImage(path) => write!(
                f,
                "O arquivo \"{path}\" não é uma imagem suportada para pré-visualização."
            ),
            AttachmentError::Io(action, path, error) => write!(
                f,
                "Falha ao {} ({path}): {error}",
                action.label(Locale::PtBr)
            ),
            AttachmentError::Randomness(error) => write!(f, "{error}"),
            AttachmentError::Db(error) => write!(f, "{error}"),
        }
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
