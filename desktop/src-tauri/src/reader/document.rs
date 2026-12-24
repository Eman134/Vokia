use std::path::{Path, PathBuf};

use anydoc::{ConvertError, Format};

use super::{front_matter, html, ReadError};
use crate::i18n::{self, Locale};

// Também é o teto do /v2/parse da Firecrawl, usado como reserva para OCR.
const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;
const VERBATIM_PREFIX: &str = r"\\?\";
const HTML_EXTENSIONS: [&str; 3] = ["html", "htm", "xhtml"];

// Só arquivos do projeto: impede que um agente leia ~/.ssh e o despeje na conversa ou na nuvem.
pub fn locate_project_file(
    raw: &str,
    project_dir: &Path,
    allowed_roots: &[PathBuf],
    locale: Locale,
) -> Result<PathBuf, String> {
    let requested = Path::new(raw.trim());
    let joined = if requested.is_absolute() {
        requested.to_path_buf()
    } else {
        project_dir.join(requested)
    };
    let file = joined.canonicalize().map_err(|error| {
        let path = joined.display().to_string();
        let err = error.to_string();
        i18n::format(locale, "reader.fileNotFound", &[("path", &path), ("error", &err)])
    })?;
    let inside_project = allowed_roots
        .iter()
        .filter_map(|root| root.canonicalize().ok())
        .any(|root| file.starts_with(root));
    if !inside_project {
        return Err(i18n::text(locale, "reader.outsideProject").to_string());
    }
    let size = file.metadata().map_err(|error| error.to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Err(i18n::text(locale, "reader.exceedsLimit").to_string());
    }
    Ok(file)
}

pub fn resolve_project_file(
    raw: &str,
    project_dir: &Path,
    allowed_roots: &[PathBuf],
    locale: Locale,
) -> Result<PathBuf, String> {
    let file = locate_project_file(raw, project_dir, allowed_roots, locale)?;
    ensure_supported(&file, locale)?;
    Ok(file)
}

pub fn ensure_supported(file: &Path, locale: Locale) -> Result<(), String> {
    if is_supported(file) {
        return Ok(());
    }
    Err(i18n::text(locale, "reader.unsupportedFormat").to_string())
}

// Documento vira Markdown; texto puro (Markdown, código, log) segue como está; binário é recusado.
pub async fn file_to_text(file: PathBuf, locale: Locale) -> Result<String, ReadError> {
    if is_supported(&file) {
        return document_to_markdown(file, locale).await;
    }
    let bytes = tokio::fs::read(&file).await.map_err(|error| {
        ReadError::Failed(i18n::format(
            locale,
            "readerExt.readFailed",
            &[("path", &file.display().to_string()), ("error", &error.to_string())],
        ))
    })?;
    String::from_utf8(bytes)
        .ok()
        .filter(|text| !text.contains('\0'))
        .ok_or_else(|| ReadError::Failed(i18n::text(locale, "readerExt.noReadableText").to_string()))
}

pub async fn document_to_markdown(file: PathBuf, locale: Locale) -> Result<String, ReadError> {
    tokio::task::spawn_blocking(move || {
        let bytes = std::fs::read(&file).map_err(|error| {
            ReadError::Failed(i18n::format(
                locale,
                "readerExt.readFailed",
                &[("path", &file.display().to_string()), ("error", &error.to_string())],
            ))
        })?;
        let source = display_path(&file);
        if html_extension(&file) {
            let page = html::to_markdown(&String::from_utf8_lossy(&bytes), None, false);
            return Ok(front_matter(&source, page.title.as_deref(), &page.markdown));
        }
        let format = Format::from_bytes(&bytes).or_else(|| Format::from_path(&file));
        let markdown = bytes_to_markdown(&bytes, format, locale)?;
        Ok(front_matter(&source, None, &markdown))
    })
    .await
    .map_err(|error| {
        ReadError::Failed(i18n::format(
            locale,
            "readerExt.conversionFailed",
            &[("error", &error.to_string())],
        ))
    })?
}

pub(super) fn bytes_to_markdown(bytes: &[u8], format: Option<Format>, locale: Locale) -> Result<String, ReadError> {
    let format = format.ok_or_else(|| {
        ReadError::Failed(i18n::text(locale, "readerExt.unrecognizedFormat").to_string())
    })?;
    anydoc::to_markdown_bytes(bytes, format).map_err(|error| convert_error(error, locale))
}

pub(super) fn detect_format(bytes: &[u8]) -> Option<Format> {
    Format::from_bytes(bytes)
}

fn convert_error(error: ConvertError, locale: Locale) -> ReadError {
    match error {
        ConvertError::NeedsOcr { .. } => ReadError::NeedsCloud(i18n::format(
            locale,
            "readerExt.needsOcr",
            &[("error", &error.to_string())],
        )),
        ConvertError::Encrypted => {
            ReadError::Failed(i18n::text(locale, "readerExt.encrypted").to_string())
        }
        other => ReadError::Failed(i18n::format(
            locale,
            "readerExt.cannotConvert",
            &[("error", &other.to_string())],
        )),
    }
}

// `canonicalize` no Windows devolve `\\?\C:\...`; o agente reconhece o caminho comum.
fn display_path(file: &Path) -> String {
    let path = file.display().to_string();
    path.strip_prefix(VERBATIM_PREFIX).map(str::to_string).unwrap_or(path)
}

fn is_supported(file: &Path) -> bool {
    html_extension(file) || Format::from_path(file).is_some()
}

fn html_extension(file: &Path) -> bool {
    file.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| HTML_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}
