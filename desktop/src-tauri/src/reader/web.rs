use std::time::Duration;

use anydoc::Format;
use encoding_rs::{Encoding, UTF_8};
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use url::Url;

use super::document::{bytes_to_markdown, detect_format};
use super::html::{self, visible_chars};
use super::{front_matter, ReadError};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_BODY_BYTES: usize = 25 * 1024 * 1024;
// Identificar-se é o que sites como a Wikipédia exigem: UA fingindo ser navegador leva 429.
const USER_AGENT: &str = concat!("Mozilla/5.0 (compatible; Vokia/", env!("CARGO_PKG_VERSION"), "; desktop web reader)");
const ACCEPT_PAGES: &str = "text/html,application/xhtml+xml,application/pdf;q=0.9,*/*;q=0.8";
// Respostas típicas de proteção anti-robô; um navegador de verdade (a Firecrawl) costuma passar.
const BLOCKED_STATUSES: [u16; 4] = [401, 403, 429, 503];
const CHARSET_SNIFF_BYTES: usize = 2048;
const CHARSET_PARAM: &str = "charset=";
const SCRIPT_TAG: &str = "<script";
// Casca de SPA (React, Vue...): sem JavaScript sobra quase nada. Páginas curtas de verdade passam disso.
const JS_SHELL_MAX_CHARS: usize = 40;
const HTML_MIMES: [&str; 2] = ["text/html", "application/xhtml+xml"];
const CSV_MIME: &str = "text/csv";
const TEXT_MIMES: [&str; 3] = ["application/json", "application/xml", "application/rss+xml"];

pub async fn scrape(raw_url: &str, only_main_content: bool) -> Result<String, ReadError> {
    let locale = crate::i18n::Locale::PtBr;
    let url = Url::parse(raw_url.trim()).map_err(|error| {
        ReadError::Failed(crate::i18n::format(
            locale,
            "readerExt.invalidUrl",
            &[("url", raw_url), ("error", &error.to_string())],
        ))
    })?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(ReadError::Failed(
            crate::i18n::text(locale, "readerExt.httpOnly").to_string(),
        ));
    }
    let page = fetch(url).await?;
    tokio::task::spawn_blocking(move || render(&page, only_main_content))
        .await
        .map_err(|error| {
            ReadError::Failed(crate::i18n::format(
                locale,
                "readerExt.pageConversionFailed",
                &[("error", &error.to_string())],
            ))
        })?
}

struct FetchedPage {
    url: String,
    content_type: String,
    body: Vec<u8>,
}

async fn fetch(url: Url) -> Result<FetchedPage, ReadError> {
    crate::tls::install_crypto_provider();
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|error| ReadError::Failed(format!("Falha ao inicializar cliente HTTP: {error}")))?;
    let mut response = client
        .get(url.clone())
        .header(ACCEPT, ACCEPT_PAGES)
        .send()
        .await
        .map_err(|error| ReadError::Failed(format!("Falha ao acessar {url}: {error}")))?;
    let status = response.status();
    if !status.is_success() {
        let message = format!("{url} respondeu {status}.");
        return Err(if BLOCKED_STATUSES.contains(&status.as_u16()) {
            ReadError::NeedsCloud(format!("{message} O site parece barrar acesso automatizado."))
        } else {
            ReadError::Failed(message)
        });
    }
    if response.content_length().is_some_and(|length| length > MAX_BODY_BYTES as u64) {
        return Err(too_large(&url));
    }
    let final_url = response.url().to_string();
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| ReadError::Failed(format!("Falha ao baixar {url}: {error}")))?
    {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(too_large(&url));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(FetchedPage { url: final_url, content_type, body })
}

fn render(page: &FetchedPage, only_main_content: bool) -> Result<String, ReadError> {
    let mime = page.content_type.split(';').next().unwrap_or_default().trim();
    // PDF e Office podem vir com qualquer content-type (octet-stream é comum): vale a assinatura.
    if let Some(format) = detect_format(&page.body) {
        return Ok(front_matter(&page.url, None, &bytes_to_markdown(&page.body, Some(format))?));
    }
    if mime == CSV_MIME {
        return Ok(front_matter(&page.url, None, &bytes_to_markdown(&page.body, Some(Format::Csv))?));
    }
    let text = decode(&page.body, &page.content_type);
    if HTML_MIMES.contains(&mime) || (mime.is_empty() && text.trim_start().starts_with('<')) {
        let converted = html::to_markdown(&text, Some(&page.url), only_main_content);
        if visible_chars(&converted.markdown) < JS_SHELL_MAX_CHARS && text.contains(SCRIPT_TAG) {
            return Err(ReadError::NeedsCloud(crate::i18n::format(
                crate::i18n::Locale::PtBr,
                "readerExt.needsJsBrowser",
                &[("url", &page.url), ("preview", converted.markdown.trim())],
            )));
        }
        return Ok(front_matter(&page.url, converted.title.as_deref(), &converted.markdown));
    }
    if mime.starts_with("text/") || TEXT_MIMES.contains(&mime) {
        return Ok(front_matter(&page.url, None, &text));
    }
    Err(ReadError::Failed(crate::i18n::format(
        crate::i18n::Locale::PtBr,
        "readerExt.unreadableContentType",
        &[("url", &page.url), ("mime", mime)],
    )))
}

fn decode(body: &[u8], content_type: &str) -> String {
    let sniffed = String::from_utf8_lossy(&body[..body.len().min(CHARSET_SNIFF_BYTES)]).to_ascii_lowercase();
    let encoding = charset_label(content_type)
        .or_else(|| charset_label(&sniffed))
        .and_then(|label| Encoding::for_label(label.as_bytes()))
        .unwrap_or(UTF_8);
    encoding.decode(body).0.into_owned()
}

// Serve tanto ao cabeçalho Content-Type quanto ao <meta charset> do início do HTML.
fn charset_label(text: &str) -> Option<String> {
    let start = text.find(CHARSET_PARAM)? + CHARSET_PARAM.len();
    let label: String = text[start..]
        .trim_start_matches(['"', '\''])
        .chars()
        .take_while(|char| char.is_ascii_alphanumeric() || matches!(char, '-' | '_'))
        .collect();
    (!label.is_empty()).then_some(label)
}

fn too_large(url: &Url) -> ReadError {
    ReadError::Failed(format!("{url} passa de 25 MB, o limite de leitura."))
}
