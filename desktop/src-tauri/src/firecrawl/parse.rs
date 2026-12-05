use std::path::{Path, PathBuf};

use reqwest::multipart::{Form, Part};
use serde_json::{json, Map, Value};

use crate::i18n::{tr, Locale};

pub const PARSE_TOOL: &str = "firecrawl_parse";
const PARSE_ENDPOINT: &str = "/v2/parse";
const FILE_PATH_ARG: &str = "filePath";
const FORMATS_OPTION: &str = "formats";
const DEFAULT_FORMAT: &str = "markdown";
const JSON_MIME: &str = "application/json";
// Teto documentado do /v2/parse por requisição.
const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;
const SUPPORTED_EXTENSIONS: [&str; 20] = [
    "html", "htm", "xhtml", "pdf", "docx", "doc", "docm", "odt", "ods", "odp", "rtf", "xlsx",
    "xls", "xlsm", "xlsb", "pptx", "ppt", "pptm", "epub", "csv",
];

// Arquivo só sai da máquina se estiver numa pasta do projeto; impede o agente de mandar ~/.ssh à nuvem.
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
            "Só arquivos da pasta do projeto, dos anexos ou dos worktrees dele podem ser enviados ao Firecrawl.",
            "Only files in the project folder, its attachments or its worktrees can be sent to Firecrawl.",
        )
        .to_string());
    }
    let extension = file
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !SUPPORTED_EXTENSIONS.contains(&extension.as_str()) {
        return Err(format!(
            "{} {}",
            tr(
                locale,
                "Formato não suportado pelo Firecrawl parse. Use:",
                "Format not supported by Firecrawl parse. Use:"
            ),
            SUPPORTED_EXTENSIONS.join(", ")
        ));
    }
    let size = file.metadata().map_err(|error| error.to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Err(tr(
            locale,
            "O arquivo passa de 50 MB, o limite do Firecrawl parse.",
            "The file exceeds 50 MB, the Firecrawl parse limit.",
        )
        .to_string());
    }
    Ok(file)
}

pub fn file_path_argument(arguments: &Value) -> Option<&str> {
    arguments
        .get(FILE_PATH_ARG)
        .and_then(Value::as_str)
        .filter(|path| !path.trim().is_empty())
}

// O restante dos argumentos vira `options` do /v2/parse (formats, parsers, redactPII, timeout...).
fn parse_options(arguments: &Value) -> Value {
    let mut options: Map<String, Value> = arguments.as_object().cloned().unwrap_or_default();
    options.remove(FILE_PATH_ARG);
    options
        .entry(FORMATS_OPTION)
        .or_insert_with(|| json!([DEFAULT_FORMAT]));
    Value::Object(options)
}

pub async fn parse_file(
    api_base: &str,
    api_key: Option<&str>,
    file: &Path,
    arguments: &Value,
) -> Result<String, String> {
    let bytes = tokio::fs::read(file)
        .await
        .map_err(|error| format!("Falha ao ler {}: {error}", file.display()))?;
    let file_name = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let options = Part::text(parse_options(arguments).to_string())
        .mime_str(JSON_MIME)
        .map_err(|error| error.to_string())?;
    let form = Form::new()
        .part("file", Part::bytes(bytes).file_name(file_name))
        .part("options", options);

    crate::tls::install_crypto_provider();
    let client = reqwest::Client::builder()
        .build()
        .map_err(|error| format!("Falha ao inicializar cliente HTTP: {error}"))?;
    let mut request = client
        .post(format!("{}{PARSE_ENDPOINT}", api_base.trim_end_matches('/')))
        .multipart(form);
    if let Some(key) = api_key {
        request = request.bearer_auth(key);
    }
    let response = request
        .send()
        .await
        .map_err(|error| format!("Falha ao enviar o arquivo ao Firecrawl: {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("Resposta inválida do Firecrawl parse ({status}): {error}"))?;
    parsed_content(&body)
}

fn parsed_content(body: &Value) -> Result<String, String> {
    if body.get("success").and_then(Value::as_bool) != Some(true) {
        return Err(body
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("O Firecrawl não conseguiu processar o arquivo.")
            .to_string());
    }
    let data = body.get("data").unwrap_or(&Value::Null);
    Ok(data
        .get(DEFAULT_FORMAT)
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| data.to_string()))
}
