use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::{Binding, ExchangeSlot, McpServer, Token};
use crate::events::Agent;

pub const IO_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Reply {
    pub status: u16,
    pub body: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|error| panic!("corpo não é JSON ({error}): {:?}", self.body))
    }

    pub fn error_code(&self) -> i64 {
        self.json()["error"]["code"]
            .as_i64()
            .unwrap_or_else(|| panic!("a resposta não tem error.code: {}", self.body))
    }
}

pub struct Request<'a> {
    method: &'a str,
    host: Option<String>,
    token: Option<&'a str>,
    authorization: Option<String>,
    origin: Option<&'a str>,
    pub body: Vec<u8>,
}

impl<'a> Request<'a> {
    pub fn post(port: u16, token: &'a Token, body: Value) -> Request<'a> {
        Request {
            method: "POST",
            host: Some(format!("127.0.0.1:{port}")),
            token: Some(token.as_str()),
            authorization: None,
            origin: None,
            body: body.to_string().into_bytes(),
        }
    }

    pub fn raw_authorization(mut self, value: &str) -> Request<'a> {
        self.token = None;
        self.authorization = Some(value.to_string());
        self
    }

    pub fn without_authorization(mut self) -> Request<'a> {
        self.token = None;
        self
    }

    pub fn with_host(mut self, host: &str) -> Request<'a> {
        self.host = Some(host.to_string());
        self
    }

    pub fn with_origin(mut self, origin: &'a str) -> Request<'a> {
        self.origin = Some(origin);
        self
    }

    pub fn with_method(mut self, method: &'a str) -> Request<'a> {
        self.method = method;
        self
    }

    pub fn with_body(mut self, body: Vec<u8>) -> Request<'a> {
        self.body = body;
        self
    }

    pub fn render(&self) -> Vec<u8> {
        let mut head = format!("{} /mcp HTTP/1.1\r\n", self.method);
        if let Some(host) = &self.host {
            head.push_str(&format!("Host: {host}\r\n"));
        }
        if let Some(token) = self.token {
            head.push_str(&format!("Authorization: Bearer {token}\r\n"));
        }
        if let Some(value) = &self.authorization {
            head.push_str(&format!("Authorization: {value}\r\n"));
        }
        if let Some(origin) = self.origin {
            head.push_str(&format!("Origin: {origin}\r\n"));
        }
        head.push_str("Content-Type: application/json\r\n");
        head.push_str(&format!("Content-Length: {}\r\n", self.body.len()));
        head.push_str("Connection: close\r\n\r\n");
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(&self.body);
        bytes
    }
}

pub fn parse_reply(raw: &[u8]) -> Reply {
    let text = String::from_utf8_lossy(raw).into_owned();
    let status = text
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_else(|| panic!("resposta HTTP sem status: {text:?}"));
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let body = if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        dechunk(body)
    } else {
        body.to_string()
    };
    Reply { status, body }
}

pub fn dechunk(body: &str) -> String {
    let mut rest = body;
    let mut out = String::new();
    while let Some((size_line, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size_line.trim(), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        out.push_str(&after[..size]);
        rest = &after[size + 2..];
    }
    out
}

pub async fn send(port: u16, request: &Request<'_>) -> Reply {
    let mut stream = tokio::time::timeout(IO_TIMEOUT, TcpStream::connect(("127.0.0.1", port)))
        .await
        .expect("conectar demorou")
        .expect("o servidor deveria aceitar conexão em 127.0.0.1");
    // O servidor pode responder 413 e fechar antes de consumir o corpo inteiro: o erro de escrita não importa.
    let _ = stream.write_all(&request.render()).await;
    let mut raw = Vec::new();
    let _ = tokio::time::timeout(IO_TIMEOUT, stream.read_to_end(&mut raw)).await;
    parse_reply(&raw)
}

pub fn port_of(server: &McpServer) -> u16 {
    server
        .url()
        .rsplit(':')
        .next()
        .and_then(|tail| tail.strip_suffix("/mcp"))
        .and_then(|port| port.parse().ok())
        .unwrap_or_else(|| panic!("url sem porta: {}", server.url()))
}

pub fn binding(agent: &str, name: &str) -> Binding {
    Binding {
        room_id: None,
        project_id: 1,
        agent: Agent::from_stored(agent).expect("id de agente válido no teste"),
        agent_name: name.to_string(),
        slot: ExchangeSlot::default(),
        scope: crate::mcp::ToolScope::Coordinator,
        shell: None,
    }
}

pub fn rpc(id: i64, method: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method })
}

pub fn run<T>(scenario: impl std::future::Future<Output = T>) -> T {
    tauri::async_runtime::block_on(scenario)
}

pub const TEST_APP_IDENTIFIER: &str = "com.vokia.desktop.cargo-test";

// app_data_dir() deriva do identificador: um identificador por pasta de dados isola artifacts/ entre mundos de teste.
pub fn test_identifier(data_dir: &std::path::Path) -> String {
    let scope: String = data_dir
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("data")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    format!("{TEST_APP_IDENTIFIER}.{scope}")
}

// Remove a pasta de dados do app de teste; sem isto cada execução deixaria uma pasta em %APPDATA%.
pub fn remove_app_data(app: &tauri::App) {
    use tauri::Manager;
    if let Ok(dir) = app.path().app_data_dir() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

// App Tauri real (runtime Wry, sem janelas) só para o servidor MCP ter AppHandle, banco e eventos.
pub fn build_app(data_dir: &std::path::Path) -> tauri::App {
    use tauri::Manager;
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    // Sem identificador de teste, worktrees de teste cairiam nos dados reais do app.
    context.config_mut().identifier = test_identifier(data_dir);
    // Decisões abertas pelo app passam pelo plugin de notificação; sem ele, `state()` entra em pânico.
    let app = tauri::Builder::default()
        .any_thread()
        .plugin(tauri_plugin_notification::init())
        .build(context)
        .expect("o app de teste deveria abrir");
    for dir in [app.path().app_data_dir(), app.path().app_local_data_dir()] {
        crate::test_dirs::remove_after_run(&dir.expect("pasta de dados do app de teste"));
    }
    let agents = crate::agents::AgentRegistry::load(data_dir);
    app.manage(crate::roles::RoleRegistry::load(data_dir, &agents));
    let db = crate::db::DbState::open(data_dir);
    // Sem isto a suíte dispararia toasts reais no desktop de quem roda os testes.
    if let Some(open) = db.db() {
        open.save_setting("notifications_enabled", "false")
            .expect("o banco de teste deveria aceitar a configuração");
    }
    app.manage(db);
    app.manage(crate::providers::ProviderRegistry::load(data_dir));
    app.manage(agents);
    app.manage(crate::state::AppState::default());
    app
}

// O app não tem provedor padrão: o teste escolhe o "claude" como LLM padrão, apontando para a CLI falsa.
pub fn use_fake_claude(app: &tauri::App, program: &std::path::Path) {
    use_fake_provider(app, "claude", program);
}

pub fn use_fake_provider(app: &tauri::App, id: &str, program: &std::path::Path) {
    use tauri::Manager;
    let providers = app.state::<crate::providers::ProviderRegistry>();
    let mut provider = providers.get(id).expect("preset do provedor");
    provider.default_command = format!("'{}'", program.display());
    providers.save_provider(provider).expect("provedor falso");
    use_provider(app, id);
}

pub fn use_provider(app: &tauri::App, id: &str) {
    use tauri::Manager;
    let target = crate::orchestrator::fallback::LlmTarget {
        cli: id.to_string(),
        model_tier: None,
        model: None,
        reasoning_effort: None,
    };
    app.state::<crate::db::DbState>()
        .require()
        .expect("banco de teste")
        .save_setting(
            crate::db::SETTING_ACTIVE_LLM,
            &serde_json::to_string(&target).expect("LLM padrão"),
        )
        .expect("LLM padrão salvo");
}

static NEXT_CLI_DIR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub struct FakeCli {
    dir: std::path::PathBuf,
    pub program: std::path::PathBuf,
}

impl FakeCli {
    // Imprime `stdout` como está e guarda os argumentos e a configuração do OpenCode que recebeu.
    pub fn recording(name: &str, stdout: &str) -> FakeCli {
        FakeCli::compile(
            name,
            &format!(
                "use std::io::Read; fn main() {{ let args: Vec<String> = std::env::args().skip(1).collect(); \
                 let config = std::env::var(\"OPENCODE_CONFIG_CONTENT\").unwrap_or_default(); \
                 let log = std::env::current_exe().unwrap().with_file_name(\"args.txt\"); \
                 std::fs::write(log, format!(\"{{}}\\n{{}}\", args.join(\"\\n\"), config)).unwrap(); \
                 let mut input = String::new(); let _ = std::io::stdin().read_to_string(&mut input); \
                 println!(\"{{}}\", {stdout:?}); }}"
            ),
        )
    }

    pub fn received(&self) -> String {
        std::fs::read_to_string(self.dir.join("args.txt")).unwrap_or_default()
    }

    // Um executável real: no Windows um .cmd não recebe a mensagem (com quebras de linha) como argumento.
    pub fn new(answer: &str) -> FakeCli {
        let line = json!({ "type": "result", "subtype": "success", "result": answer, "is_error": false });
        Self::from_source(&format!("fn main() {{ println!(\"{{}}\", {:?}); }}", line.to_string()))
    }

    // Programa Rust completo, para os testes em que a CLI reage ao que recebeu.
    pub fn from_source(code: &str) -> FakeCli {
        Self::compile("claude", code)
    }

    fn compile(name: &str, code: &str) -> FakeCli {
        let dir = crate::test_dirs::temp_dir().join(format!(
            "vokia-fake-cli-{}-{}",
            std::process::id(),
            NEXT_CLI_DIR.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).expect("pasta do CLI falso");
        let source = dir.join("fake_cli.rs");
        std::fs::write(&source, code).expect("fonte do CLI falso");
        let program = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let status = std::process::Command::new("rustc")
            .arg(&source)
            .arg("-o")
            .arg(&program)
            .status()
            .expect("rustc deveria estar disponível nos testes");
        assert!(status.success(), "falha ao compilar o CLI falso");
        FakeCli { dir, program }
    }
}

impl Drop for FakeCli {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
