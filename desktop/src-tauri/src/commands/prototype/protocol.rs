use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use tauri::http::{header, Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext};

pub(crate) const PROTO_SCHEME: &str = "vokia-proto";
const MAX_CACHED_FRAMES: usize = 256;
// CSP isolada do iframe: permite scripts inline do protótipo e da ponte sem afrouxar o `script-src 'self'` do app.
const FRAME_CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob: asset: https://asset.localhost http://asset.localhost; media-src data: blob: asset: https://asset.localhost http://asset.localhost; font-src data: asset: https://asset.localhost http://asset.localhost; connect-src 'none'; form-action 'none';";

#[derive(Default)]
pub(crate) struct PrototypeFrameCache {
    next_id: AtomicU64,
    entries: Mutex<CacheEntries>,
}

#[derive(Default)]
struct CacheEntries {
    order: VecDeque<String>,
    html_by_id: HashMap<String, String>,
}

impl PrototypeFrameCache {
    pub(crate) fn insert(&self, html: String) -> String {
        let token = format!("frame-{}", self.next_id.fetch_add(1, Ordering::Relaxed) + 1);
        let mut guard = self.entries.lock().unwrap_or_else(|poison| poison.into_inner());
        guard.html_by_id.insert(token.clone(), html);
        guard.order.push_back(token.clone());
        while guard.order.len() > MAX_CACHED_FRAMES {
            if let Some(oldest) = guard.order.pop_front() {
                guard.html_by_id.remove(&oldest);
            }
        }
        token
    }

    pub(crate) fn get(&self, token: &str) -> Option<String> {
        let guard = self.entries.lock().unwrap_or_else(|poison| poison.into_inner());
        guard.html_by_id.get(token).cloned()
    }
}

pub(crate) fn frame_url(token: &str) -> String {
    if cfg!(any(target_os = "windows", target_os = "android")) {
        format!("http://{PROTO_SCHEME}.localhost/{token}.html")
    } else {
        format!("{PROTO_SCHEME}://localhost/{token}.html")
    }
}

pub(crate) fn handle_proto_request<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    let path = request.uri().path().trim_start_matches('/');
    let token = path.strip_suffix(".html").unwrap_or(path);
    let cache = ctx.app_handle().state::<PrototypeFrameCache>();
    let Some(html) = cache.get(token) else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .body(Vec::new())
            .unwrap_or_else(|_| Response::new(Vec::new()));
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CONTENT_SECURITY_POLICY, FRAME_CSP)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CACHE_CONTROL, "no-store")
        .body(html.into_bytes())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::{frame_url, PrototypeFrameCache, MAX_CACHED_FRAMES};

    #[test]
    fn cache_evicts_oldest_entries_beyond_cap() {
        let cache = PrototypeFrameCache::default();
        let first = cache.insert("<p>0</p>".to_string());
        let mut last = String::new();
        for index in 1..=MAX_CACHED_FRAMES {
            last = cache.insert(format!("<p>{index}</p>"));
        }
        assert!(cache.get(&first).is_none());
        assert_eq!(cache.get(&last).as_deref(), Some(format!("<p>{MAX_CACHED_FRAMES}</p>").as_str()));
        assert!(frame_url(&last).ends_with(&format!("/{last}.html")));
    }
}
