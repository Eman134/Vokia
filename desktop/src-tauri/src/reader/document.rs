use std::path::{Path, PathBuf};

use anydoc::{ConvertError, Format};

use super::{front_matter, html, ReadError};
use crate::i18n::{tr, Locale};

// Também é o teto do /v2/parse da Firecrawl, usado como reserva para OCR.
const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;
const VERBATIM_PREFIX: &str = r"\\?\";
const HTML_EXTENSIONS: [&str; 3] = ["html", "htm", "xhtml"];

// Só arquivos do projeto: impede que um agente leia ~/.ssh e o despeje na conversa ou na nuvem.
pub fn resolve_project_file(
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
        format!(
            "{} {}: {error}",
            tr(locale, "Arquivo não encontrado", "File not found"),
            joined.display()
        )
    })?;
    let inside_project = allowed_roots
        .iter()
        .filter_map(|root| root.canonicalize().ok())
        .any(|root| file.starts_with(root));
    if !inside_project {
        return Err(tr(
            locale,
            "Só arquivos da pasta do projeto, dos anexos ou dos worktrees dele podem ser lidos.",
            "Only files in the project folder, its attachments or its worktrees can be read.",
        )
        .to_string());
    }
    if !is_supported(&file) {
        return Err(tr(
            locale,
            "Formato não suportado. Use PDF, Word (doc, docx), Excel (xls, xlsx, xlsb, ods), PowerPoint (ppt, pptx, odp), ODT, RTF, EPUB, CSV ou HTML.",
            "Format not supported. Use PDF, Word (doc, docx), Excel (xls, xlsx, xlsb, ods), PowerPoint (ppt, pptx, odp), ODT, RTF, EPUB, CSV or HTML.",
        )
        .to_string());
    }
    let size = file.metadata().map_err(|error| error.to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Err(tr(
            locale,
            "O arquivo passa de 50 MB, o limite de leitura.",
            "The file exceeds 50 MB, the read limit.",
        )
        .to_string());
    }
    Ok(file)
}

pub async fn document_to_markdown(file: PathBuf) -> Result<String, ReadError> {
    tokio::task::spawn_blocking(move || {
        let bytes = std::fs::read(&file)
            .map_err(|error| ReadError::Failed(format!("Falha ao ler {}: {error}", file.display())))?;
        let source = display_path(&file);
        if html_extension(&file) {
            let page = html::to_markdown(&String::from_utf8_lossy(&bytes), None, false);
            return Ok(front_matter(&source, page.title.as_deref(), &page.markdown));
        }
        let format = Format::from_bytes(&bytes).or_else(|| Format::from_path(&file));
        let markdown = bytes_to_markdown(&bytes, format)?;
        Ok(front_matter(&source, None, &markdown))
    })
    .await
    .map_err(|error| ReadError::Failed(format!("A conversão do documento falhou: {error}")))?
}

pub(super) fn bytes_to_markdown(bytes: &[u8], format: Option<Format>) -> Result<String, ReadError> {
    let format = format.ok_or_else(|| ReadError::Failed("Formato de documento não reconhecido.".to_string()))?;
    anydoc::to_markdown_bytes(bytes, format).map_err(convert_error)
}

pub(super) fn detect_format(bytes: &[u8]) -> Option<Format> {
    Format::from_bytes(bytes)
}

fn convert_error(error: ConvertError) -> ReadError {
    match error {
        ConvertError::NeedsOcr { .. } => ReadError::NeedsCloud(format!(
            "{error}: o documento é escaneado e precisa de OCR, que só a Firecrawl faz."
        )),
        ConvertError::Encrypted => {
            ReadError::Failed("O documento está protegido por senha.".to_string())
        }
        other => ReadError::Failed(format!("Não foi possível converter o documento: {other}")),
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
