use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use anydoc::Format;
use encoding_rs::{Encoding, UTF_8};
use reqwest::header::{ACCEPT, CONTENT_TYPE, LOCATION};
use url::Url;

use super::document::{bytes_to_markdown, detect_format};
use super::html::{self, visible_chars};
use super::{front_matter, ReadError};
use crate::i18n::{self, Locale};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 5;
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
// Aviso "seu navegador não serve" no lugar do conteúdo. Um artigo que cite uma dessas frases é bem mais longo.
const BROWSER_NOTICE_MAX_CHARS: usize = 1000;
const BROWSER_NOTICES: [&str; 11] = [
    "browser not supported",
    "browser is not supported",
    "browser isn't supported",
    "unsupported browser",
    "enable javascript",
    "javascript is disabled",
    "javascript is required",
    "requires javascript",
    "navegador não suportado",
    "ative o javascript",
    "habilite o javascript",
];
const HTML_MIMES: [&str; 2] = ["text/html", "application/xhtml+xml"];
const CSV_MIME: &str = "text/csv";
const TEXT_MIMES: [&str; 3] = ["application/json", "application/xml", "application/rss+xml"];

pub async fn scrape(raw_url: &str, only_main_content: bool, locale: Locale) -> Result<String, ReadError> {
    let url = Url::parse(raw_url.trim()).map_err(|error| {
        failed(locale, "readerExt.invalidUrl", &[("url", raw_url), ("error", &error.to_string())])
    })?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(failed(locale, "readerExt.httpOnly", &[]));
    }
    let page = fetch(url, locale).await?;
    tokio::task::spawn_blocking(move || render(&page, only_main_content, locale))
        .await
        .map_err(|error| {
            failed(locale, "readerExt.pageConversionFailed", &[("error", &error.to_string())])
        })?
}

fn failed(locale: Locale, key: &str, params: &[(&str, &str)]) -> ReadError {
    ReadError::Failed(i18n::format(locale, key, params))
}

struct FetchedPage {
    url: String,
    content_type: String,
    body: Vec<u8>,
}

// Cada salto é validado antes do GET: um redirecionamento não pode levar a um endereço interno.
async fn follow_redirects(
    client: &reqwest::Client,
    initial_url: Url,
    locale: Locale,
) -> Result<(Url, reqwest::Response), ReadError> {
    let mut url = initial_url;
    for _ in 0..=MAX_REDIRECTS {
        validate_public_url(&url, locale).await?;
        let response = client
            .get(url.clone())
            .header(ACCEPT, ACCEPT_PAGES)
            .send()
            .await
            .map_err(|error| {
                failed(locale, "readerExt.accessFailed", &[("url", url.as_str()), ("error", &error.to_string())])
            })?;
        let location = response.headers().get(LOCATION).and_then(|value| value.to_str().ok());
        let Some(location) = location.filter(|_| response.status().is_redirection()) else {
            return Ok((url, response));
        };
        let next = url.join(location).map_err(|error| {
            failed(locale, "readerExt.invalidRedirect", &[("url", url.as_str()), ("error", &error.to_string())])
        })?;
        if !matches!(next.scheme(), "http" | "https") {
            return Err(failed(locale, "readerExt.httpOnly", &[]));
        }
        url = next;
    }
    Err(failed(locale, "readerExt.tooManyRedirects", &[("url", url.as_str())]))
}

async fn fetch(initial_url: Url, locale: Locale) -> Result<FetchedPage, ReadError> {
    crate::tls::install_crypto_provider();
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| failed(locale, "readerExt.httpClientFailed", &[("error", &error.to_string())]))?;
    let (url, mut response) = follow_redirects(&client, initial_url, locale).await?;
    let status = response.status();
    if !status.is_success() {
        let blocked = BLOCKED_STATUSES.contains(&status.as_u16());
        let key = if blocked { "readerExt.accessBlocked" } else { "readerExt.badStatus" };
        let message = i18n::format(locale, key, &[("url", url.as_str()), ("status", &status.to_string())]);
        return Err(if blocked { ReadError::NeedsCloud(message) } else { ReadError::Failed(message) });
    }
    if response.content_length().is_some_and(|length| length > MAX_BODY_BYTES as u64) {
        return Err(too_large(&url, locale));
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
        .map_err(|error| failed(locale, "readerExt.downloadFailed", &[("url", url.as_str()), ("error", &error.to_string())]))?
    {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(too_large(&url, locale));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(FetchedPage { url: final_url, content_type, body })
}

fn render(page: &FetchedPage, only_main_content: bool, locale: Locale) -> Result<String, ReadError> {
    let mime = page.content_type.split(';').next().unwrap_or_default().trim();
    // PDF e Office podem vir com qualquer content-type (octet-stream é comum): vale a assinatura.
    if let Some(format) = detect_format(&page.body) {
        return Ok(front_matter(&page.url, None, &bytes_to_markdown(&page.body, Some(format), locale)?));
    }
    if mime == CSV_MIME {
        return Ok(front_matter(&page.url, None, &bytes_to_markdown(&page.body, Some(Format::Csv), locale)?));
    }
    let text = decode(&page.body, &page.content_type);
    if HTML_MIMES.contains(&mime) || (mime.is_empty() && text.trim_start().starts_with('<')) {
        let converted = html::to_markdown(&text, Some(&page.url), only_main_content);
        let has_script = text.contains(SCRIPT_TAG);
        let visible = visible_chars(&converted.markdown);
        if has_script && visible < JS_SHELL_MAX_CHARS {
            return Err(ReadError::NeedsCloud(i18n::format(
                locale,
                "readerExt.needsJsBrowser",
                &[("url", &page.url), ("preview", converted.markdown.trim())],
            )));
        }
        if has_script && visible < BROWSER_NOTICE_MAX_CHARS && asks_for_browser(&converted.markdown) {
            return Err(ReadError::NeedsCloud(i18n::format(locale, "readerExt.unsupportedBrowser", &[("url", &page.url)])));
        }
        return Ok(front_matter(&page.url, converted.title.as_deref(), &converted.markdown));
    }
    if mime.starts_with("text/") || TEXT_MIMES.contains(&mime) {
        return Ok(front_matter(&page.url, None, &text));
    }
    Err(failed(locale, "readerExt.unreadableContentType", &[("url", &page.url), ("mime", mime)]))
}

fn asks_for_browser(markdown: &str) -> bool {
    let text = markdown.to_lowercase();
    BROWSER_NOTICES.iter().any(|notice| text.contains(notice))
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

fn too_large(url: &Url, locale: Locale) -> ReadError {
    failed(locale, "readerExt.pageTooLarge", &[("url", url.as_str())])
}

async fn validate_public_url(url: &Url, locale: Locale) -> Result<(), ReadError> {
    let host = url
        .host_str()
        .ok_or_else(|| failed(locale, "readerExt.missingHost", &[("url", url.as_str())]))?;
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    if cfg!(not(test))
        && (lower == "localhost" || lower.ends_with(".localhost") || lower.ends_with(".local"))
    {
        return Err(failed(locale, "readerExt.localHostBlocked", &[("host", host)]));
    }
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
        if !(cfg!(test) && ip.is_loopback()) && is_blocked_ip(ip) {
            return Err(failed(locale, "readerExt.privateAddressBlocked", &[("ip", &ip.to_string())]));
        }
        return Ok(());
    }
    let port = url.port_or_known_default().unwrap_or(80);
    let addrs = tokio::net::lookup_host((host, port))
        .await
        .map_err(|error| failed(locale, "readerExt.resolveFailed", &[("host", host), ("error", &error.to_string())]))?;
    for addr in addrs {
        if !(cfg!(test) && addr.ip().is_loopback()) && is_blocked_ip(addr.ip()) {
            return Err(failed(
                locale,
                "readerExt.hostResolvedPrivate",
                &[("host", host), ("ip", &addr.ip().to_string())],
            ));
        }
    }
    Ok(())
}

fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_v4(v4),
        IpAddr::V6(v6) => is_blocked_v6(v6),
    }
}

fn is_blocked_v4(v4: Ipv4Addr) -> bool {
    let [a, b, _, _] = v4.octets();
    v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_broadcast()
        || v4.is_documentation()
        || v4.is_unspecified()
        || v4.is_multicast()
        || (a == 100 && (64..=127).contains(&b))
}

fn is_blocked_v6(v6: Ipv6Addr) -> bool {
    if let Some(v4) = v6.to_ipv4_mapped() {
        return is_blocked_v4(v4);
    }
    let seg0 = v6.segments()[0];
    v6.is_loopback()
        || v6.is_unspecified()
        || v6.is_multicast()
        || (seg0 & 0xfe00) == 0xfc00
        || (seg0 & 0xffc0) == 0xfe80
}
