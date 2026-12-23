use std::path::Path;

use reqwest::multipart::{Form, Part};
use serde_json::{json, Map, Value};

pub const PARSE_TOOL: &str = "firecrawl_parse";
pub const SCRAPE_TOOL: &str = "firecrawl_scrape";
const PARSE_ENDPOINT: &str = "/v2/parse";
const FILE_PATH_ARG: &str = "filePath";
const FORMATS_OPTION: &str = "formats";
const DEFAULT_FORMAT: &str = "markdown";
const JSON_MIME: &str = "application/json";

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
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(120))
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
