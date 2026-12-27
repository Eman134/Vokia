use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};

use super::StdioMcpServerConfig;

const PROTOCOL_VERSION: &str = "2025-03-26";
const SESSION_HEADER: &str = "mcp-session-id";
const ACCEPT_STREAMABLE: &str = "application/json, text/event-stream";
const EVENT_STREAM: &str = "text/event-stream";
const SSE_DATA_PREFIX: &str = "data:";
const BEARER_PREFIX: &str = "Bearer ";
const INITIALIZE_ID: u64 = 1;
const HTTP_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const HTTP_CLOSE_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

// Servidor MCP de terceiros entregue às CLIs junto com o do Vokia.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExternalMcpServer {
    Http {
        name: String,
        url: String,
        bearer_token: Option<String>,
    },
    Stdio(StdioMcpServerConfig),
}

impl ExternalMcpServer {
    pub fn name(&self) -> &str {
        match self {
            ExternalMcpServer::Http { name, .. } => name,
            ExternalMcpServer::Stdio(config) => &config.name,
        }
    }
}

// Cliente de uma conexão só: abre, chama ferramentas e fecha; quem chama impõe o tempo limite.
pub struct McpToolClient {
    transport: Transport,
    next_id: u64,
}

enum Transport {
    Http(HttpTransport),
    Stdio(StdioTransport),
}

struct HttpTransport {
    client: reqwest::Client,
    url: String,
    headers: HeaderMap,
}

struct StdioTransport {
    pid: Option<u32>,
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
}

impl StdioTransport {
    fn terminate(&mut self) {
        if let Some(pid) = self.pid.take() {
            crate::claude::kill_process_tree(pid);
        }
    }
}

impl Drop for StdioTransport {
    fn drop(&mut self) {
        self.terminate();
    }
}

impl McpToolClient {
    pub async fn connect(server: &ExternalMcpServer) -> Result<Self, String> {
        let transport = match server {
            ExternalMcpServer::Http {
                url, bearer_token, ..
            } => Transport::Http(HttpTransport::new(url, bearer_token.as_deref())?),
            ExternalMcpServer::Stdio(config) => Transport::Stdio(StdioTransport::spawn(config)?),
        };
        let mut client = McpToolClient {
            transport,
            next_id: INITIALIZE_ID,
        };
        client.initialize().await?;
        Ok(client)
    }

    pub async fn list_tool_names(&mut self) -> Result<Vec<String>, String> {
        let response = self.request("tools/list", json!({})).await?;
        let tools = response
            .pointer("/result/tools")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(tools
            .iter()
            .filter_map(|tool| tool.get("name").and_then(Value::as_str))
            .map(str::to_string)
            .collect())
    }

    pub async fn call_tool(&mut self, name: &str, arguments: Value) -> Result<String, String> {
        let response = self
            .request("tools/call", json!({ "name": name, "arguments": arguments }))
            .await?;
        tool_text(&response)
    }

    pub async fn close(self) {
        match self.transport {
            Transport::Http(http) => http.close().await,
            Transport::Stdio(mut stdio) => {
                stdio.terminate();
                let _ = stdio.child.wait().await;
            }
        }
    }

    async fn initialize(&mut self) -> Result<(), String> {
        self.request(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": "vokia", "version": env!("CARGO_PKG_VERSION") }
            }),
        )
        .await?;
        let notification = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        match &mut self.transport {
            Transport::Http(http) => http.notify(&notification).await,
            Transport::Stdio(stdio) => stdio.send(&notification).await,
        }
    }

    async fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let payload = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let response = match &mut self.transport {
            Transport::Http(http) => http.request(&payload, id, method == "initialize").await?,
            Transport::Stdio(stdio) => {
                stdio.send(&payload).await?;
                stdio.read_response(id).await?
            }
        };
        rpc_error(&response).map_or(Ok(response), Err)
    }
}

impl HttpTransport {
    fn new(url: &str, bearer_token: Option<&str>) -> Result<Self, String> {
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static(ACCEPT_STREAMABLE));
        if let Some(token) = bearer_token.map(str::trim).filter(|token| !token.is_empty()) {
            let value = HeaderValue::from_str(&format!("{BEARER_PREFIX}{token}"))
                .map_err(|_| "A chave do servidor MCP tem caracteres inválidos.".to_string())?;
            headers.insert(AUTHORIZATION, value);
        }
        crate::tls::install_crypto_provider();
        let client = reqwest::Client::builder()
            .timeout(HTTP_REQUEST_TIMEOUT)
            .build()
            .map_err(|err| format!("Falha ao inicializar cliente HTTP MCP: {err}"))?;
        Ok(Self {
            client,
            url: url.trim().to_string(),
            headers,
        })
    }

    async fn request(&mut self, payload: &Value, id: u64, keep_session: bool) -> Result<Value, String> {
        let response = self
            .client
            .post(&self.url)
            .headers(self.headers.clone())
            .json(payload)
            .send()
            .await
            .map_err(|err| format!("Falha ao consultar servidor MCP HTTP: {err}"))?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!("Servidor MCP HTTP respondeu com status {status}."));
        }
        if keep_session {
            if let Some(session) = response.headers().get(SESSION_HEADER).cloned() {
                self.headers.insert(SESSION_HEADER, session);
            }
        }
        let is_stream = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with(EVENT_STREAM));
        let bytes = response
            .bytes()
            .await
            .map_err(|err| format!("Falha ao ler resposta do servidor MCP HTTP: {err}"))?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err("Resposta do servidor MCP HTTP excedeu o limite máximo.".to_string());
        }
        let body = String::from_utf8_lossy(&bytes);
        if is_stream {
            response_from_event_stream(&body, id)
        } else {
            serde_json::from_str(&body)
                .map_err(|err| format!("Resposta inválida do servidor MCP HTTP: {err}"))
        }
    }

    async fn notify(&self, payload: &Value) -> Result<(), String> {
        self.client
            .post(&self.url)
            .headers(self.headers.clone())
            .json(payload)
            .send()
            .await
            .map(|_| ())
            .map_err(|err| format!("Falha ao notificar servidor MCP HTTP: {err}"))
    }

    // Encerrar a sessão é cortesia com o servidor; se falhar ou demorar, ela expira sozinha lá.
    async fn close(self) {
        if self.headers.contains_key(SESSION_HEADER) {
            let _ = tokio::time::timeout(
                HTTP_CLOSE_TIMEOUT,
                self.client.delete(&self.url).headers(self.headers).send(),
            )
            .await;
        }
    }
}

impl StdioTransport {
    fn spawn(config: &StdioMcpServerConfig) -> Result<Self, String> {
        let mut command =
            crate::silent_process::configure_tokio_command(Path::new(config.command.trim()));
        command
            .args(&config.args)
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for (key, value) in &config.env {
            if !key.trim().is_empty() && !value.trim().is_empty() {
                command.env(key, value);
            }
        }
        if let Some(cwd) = &config.cwd {
            command.current_dir(cwd);
        }
        let mut child = command
            .spawn()
            .map_err(|err| format!("Falha ao iniciar servidor MCP '{}': {err}", config.name))?;
        let pid = child.id();
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Stdin indisponível no servidor MCP.".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Stdout indisponível no servidor MCP.".to_string())?;
        Ok(Self {
            pid,
            child,
            stdin,
            lines: BufReader::new(stdout).lines(),
        })
    }

    async fn send(&mut self, value: &Value) -> Result<(), String> {
        let line = format!("{value}\n");
        self.stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|err| format!("Falha ao enviar JSON-RPC ao MCP: {err}"))?;
        self.stdin
            .flush()
            .await
            .map_err(|err| format!("Falha ao enviar JSON-RPC ao MCP: {err}"))
    }

    async fn read_response(&mut self, expected_id: u64) -> Result<Value, String> {
        while let Some(line) = self
            .lines
            .next_line()
            .await
            .map_err(|err| format!("Falha ao ler resposta do MCP: {err}"))?
        {
            if let Some(value) = response_with_id(line.trim(), expected_id) {
                return Ok(value);
            }
        }
        Err("Servidor MCP encerrou sem responder.".to_string())
    }
}

fn response_with_id(raw: &str, expected_id: u64) -> Option<Value> {
    let value = serde_json::from_str::<Value>(raw).ok()?;
    (value.get("id").and_then(Value::as_u64) == Some(expected_id)).then_some(value)
}

fn response_from_event_stream(body: &str, expected_id: u64) -> Result<Value, String> {
    body.lines()
        .filter_map(|line| line.strip_prefix(SSE_DATA_PREFIX))
        .find_map(|data| response_with_id(data.trim(), expected_id))
        .ok_or_else(|| "Servidor MCP HTTP encerrou o stream sem responder.".to_string())
}

fn rpc_error(response: &Value) -> Option<String> {
    let error = response.get("error")?;
    Some(
        error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Erro no servidor MCP.")
            .to_string(),
    )
}

fn tool_text(response: &Value) -> Result<String, String> {
    let result = response.get("result").unwrap_or(response);
    let text = content_text(result);
    if result.get("isError").and_then(Value::as_bool).unwrap_or(false) {
        return Err(text.unwrap_or_else(|| "Erro no servidor MCP.".to_string()));
    }
    Ok(text.unwrap_or_else(|| result.to_string()))
}

fn content_text(result: &Value) -> Option<String> {
    let texts: Vec<&str> = result
        .get("content")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|item| item.get("text").and_then(Value::as_str))
        .collect();
    (!texts.is_empty()).then(|| texts.join("\n"))
}

