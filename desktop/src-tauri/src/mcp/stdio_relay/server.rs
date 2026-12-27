use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::body::{to_bytes, Body};
use axum::extract::{Path as AxumPath, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use super::config::{StdioMcpServerConfig, VokiaMcpBridge, BEARER_PREFIX};
use super::process::{INITIALIZE, INITIALIZED};
use super::state::RelayState;
use crate::i18n::{self, Locale};
use crate::mcp::{McpError, SERVER_NAME};

const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const BIND_TIMEOUT: Duration = Duration::from_secs(5);
const JSONRPC_PARSE_ERROR: i64 = -32700;
const JSONRPC_SERVER_ERROR: i64 = -32000;

pub(super) async fn start_relay_server(
    stdio_servers: Vec<StdioMcpServerConfig>,
    locale: Locale,
) -> Result<(Arc<RelayState>, oneshot::Sender<()>), McpError> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
    let listener = tokio::time::timeout(BIND_TIMEOUT, TcpListener::bind(address))
        .await
        .map_err(|_| McpError::BindTimeout)?
        .map_err(McpError::Bind)?;
    let port = listener.local_addr().map_err(McpError::Bind)?.port();
    let state = Arc::new(RelayState::new(port, stdio_servers, locale));

    let router = Router::new()
        .route(
            "/mcp/{server}",
            post(handle_post_mcp)
                .get(handle_get_mcp)
                .delete(handle_delete_mcp),
        )
        .with_state(Arc::clone(&state));

    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let state_for_shutdown = Arc::clone(&state);
    tokio::spawn(async move {
        let server = axum::serve(listener, router).with_graceful_shutdown(async move {
            let _ = shutdown_rx.await;
        });
        let _ = server.await;
        state_for_shutdown.shutdown().await;
    });
    Ok((state, shutdown_tx))
}

fn jsonrpc_error(status: StatusCode, id: Value, code: i64, message: &str) -> Response {
    let body = json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } });
    (status, Json(body)).into_response()
}

async fn handle_get_mcp(State(state): State<Arc<RelayState>>, headers: HeaderMap) -> Response {
    match state.authorize(&headers) {
        Ok(_) => StatusCode::METHOD_NOT_ALLOWED.into_response(),
        Err(status) => status.into_response(),
    }
}

async fn handle_delete_mcp(State(state): State<Arc<RelayState>>, headers: HeaderMap) -> Response {
    match state.authorize(&headers) {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(status) => status.into_response(),
    }
}

async fn handle_post_mcp(
    State(state): State<Arc<RelayState>>,
    AxumPath(server): AxumPath<String>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let session = match state.authorize(&headers) {
        Ok(session) => session,
        Err(status) => return status.into_response(),
    };
    let Ok(bytes) = to_bytes(body, MAX_BODY_BYTES).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    if server == SERVER_NAME {
        return match session.bridge {
            Some(bridge) => forward_to_vokia_bridge(&state, &bridge, &bytes).await,
            None => StatusCode::NOT_FOUND.into_response(),
        };
    }
    relay_to_stdio_server(&state, &server, &session.id, &bytes).await
}

async fn relay_to_stdio_server(state: &RelayState, server: &str, session: &str, bytes: &[u8]) -> Response {
    let Some(cfg) = state.stdio_config(server) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(payload) = serde_json::from_slice::<Value>(bytes) else {
        let message = i18n::text(state.locale(), "mcpRelay.invalidJson");
        return jsonrpc_error(
            StatusCode::BAD_REQUEST,
            Value::Null,
            JSONRPC_PARSE_ERROR,
            message,
        );
    };
    let id = payload.get("id").cloned().unwrap_or(Value::Null);
    match exchange_with_stdio(state, &cfg, session, &payload).await {
        Ok(Some(mut reply)) => {
            reply["id"] = id;
            Json(reply).into_response()
        }
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(error) => jsonrpc_error(StatusCode::BAD_GATEWAY, id, JSONRPC_SERVER_ERROR, &error),
    }
}

async fn exchange_with_stdio(
    state: &RelayState,
    cfg: &StdioMcpServerConfig,
    session: &str,
    payload: &Value,
) -> Result<Option<Value>, String> {
    let client = state.stdio_client(cfg).await?;
    match payload.get("method").and_then(Value::as_str) {
        Some(INITIALIZE) => {
            let params = payload.get("params").cloned().unwrap_or_else(|| json!({}));
            state.remember_initialize(&cfg.name, params.clone()).await;
            client.initialize(session, &params).await.map(Some)
        }
        // O relay já avisou o processo quando a apresentação terminou.
        Some(INITIALIZED) => Ok(None),
        _ => {
            if let Some(params) = state.initialize_params(&cfg.name).await {
                client.initialize(session, &params).await?;
            }
            client.send(session, payload).await
        }
    }
}

fn request_id(body: &[u8]) -> Value {
    serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|request| request.get("id").cloned())
        .unwrap_or(Value::Null)
}

async fn forward_to_vokia_bridge(
    state: &RelayState,
    bridge: &VokiaMcpBridge,
    body: &[u8],
) -> Response {
    let sent = state
        .http_client()
        .post(&bridge.url)
        .header(CONTENT_TYPE, "application/json")
        .header(AUTHORIZATION, format!("{BEARER_PREFIX}{}", bridge.token))
        .body(body.to_vec())
        .send()
        .await;
    let resp = match sent {
        Ok(resp) => resp,
        Err(error) => {
            let message = i18n::format(
                state.locale(),
                "mcpRelay.bridgeFailed",
                &[("error", &error.to_string())],
            );
            return jsonrpc_error(
                StatusCode::BAD_GATEWAY,
                request_id(body),
                JSONRPC_SERVER_ERROR,
                &message,
            );
        }
    };
    let status = StatusCode::from_u16(resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let bytes = resp.bytes().await.unwrap_or_default();
    if bytes.is_empty() {
        return status.into_response();
    }
    (status, [(CONTENT_TYPE, "application/json")], bytes).into_response()
}
