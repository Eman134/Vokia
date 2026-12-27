use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use crate::text::{t, tf};
use crate::tool_limits::TOOL_CALL_LIMIT;

const IO_TIMEOUT: Duration = Duration::from_secs(120);
const HTTP_SCHEME: &str = "http://";
const DEFAULT_PORT: &str = "80";
const LOOPBACK_HOST: &str = "127.0.0.1";
const LOCALHOST: &str = "localhost";

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Endpoint {
    pub(crate) port: u16,
    pub(crate) path: String,
}

pub(crate) fn parse_loopback_url(raw: &str) -> Result<Endpoint, String> {
    let rest = raw.trim().strip_prefix(HTTP_SCHEME).ok_or_else(|| t("cli.loopbackOnly"))?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port_str) = authority.split_once(':').unwrap_or((authority, DEFAULT_PORT));
    if host != LOOPBACK_HOST && !host.eq_ignore_ascii_case(LOCALHOST) {
        return Err(tf("cli.hostRefused", &[("host", host)]));
    }
    let port: u16 = port_str.parse().map_err(|_| tf("cli.invalidPort", &[("port", port_str)]))?;
    if port == 0 {
        return Err(t("cli.zeroPort"));
    }
    Ok(Endpoint { port, path: path.to_string() })
}

pub(crate) fn post_json(endpoint: &Endpoint, token: &str, body: &str) -> Result<(u16, String), String> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, endpoint.port));
    let mut stream = TcpStream::connect_timeout(&addr, IO_TIMEOUT)
        .map_err(|err| tf("cli.connectFailed", &[("addr", &addr.to_string()), ("error", &err.to_string())]))?;
    let _ = stream.set_read_timeout(Some(TOOL_CALL_LIMIT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));

    let request = format!(
        "POST {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        endpoint.path,
        endpoint.port,
        token.trim(),
        body.len(),
        body
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|err| tf("cli.sendFailed", &[("error", &err.to_string())]))?;
    let _ = stream.flush();

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(|err| tf("cli.readFailed", &[("error", &err.to_string())]))?;
    parse_http_response(&raw)
}

pub(crate) fn parse_http_response(raw: &[u8]) -> Result<(u16, String), String> {
    let (head_bytes, body_bytes) = if let Some(pos) = find_bytes(raw, b"\r\n\r\n") {
        (&raw[..pos], &raw[pos + 4..])
    } else if let Some(pos) = find_bytes(raw, b"\n\n") {
        (&raw[..pos], &raw[pos + 2..])
    } else {
        return Err(t("cli.malformedResponse"));
    };

    let head = String::from_utf8_lossy(head_bytes);
    let mut lines = head.lines();
    let status_line = lines.next().ok_or_else(|| t("cli.missingStatus"))?;
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| tf("cli.invalidStatusLine", &[("line", status_line)]))?;

    let is_chunked = lines.any(|line| {
        line.split_once(':').is_some_and(|(name, val)| {
            name.trim().eq_ignore_ascii_case("transfer-encoding") && val.to_ascii_lowercase().contains("chunked")
        })
    });
    let decoded = if is_chunked { decode_chunked(body_bytes)? } else { body_bytes.to_vec() };
    let body = String::from_utf8(decoded).map_err(|err| tf("cli.bodyNotUtf8", &[("error", &err.to_string())]))?;
    Ok((status, body))
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

fn decode_chunked(mut data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    while let Some(crlf) = find_bytes(data, b"\r\n") {
        let size_str = String::from_utf8_lossy(&data[..crlf]);
        let size_hex = size_str.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_hex, 16).map_err(|_| tf("cli.invalidChunkSize", &[("size", size_hex)]))?;
        data = &data[crlf + 2..];
        if size == 0 {
            break;
        }
        if data.len() < size {
            return Err(t("cli.truncatedChunk"));
        }
        out.extend_from_slice(&data[..size]);
        data = &data[size..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    Ok(out)
}
