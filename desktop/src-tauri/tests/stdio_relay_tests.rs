// Falhas cobertas: resposta de uma sessão entregue a outra com o mesmo id; processo refeito sem a apresentação do cliente;
// servidor que morre em laço sendo reiniciado sem limite; notificação esperando resposta.
use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::{McpRelayManager, RelaySessionGuard, StdioMcpServerConfig};
use crate::i18n::Locale;
use crate::mcp::support::{run, FakeCli};

// Responde fora de ordem: o pedido "lento" sai numa thread depois do "rapido". "morre" encerra o processo.
const SERVER: &str = r#"
use std::io::{BufRead, Write};
fn field(line: &str, key: &str) -> String {
    let start = line.find(&format!("\"{key}\":")).map(|at| at + key.len() + 3).unwrap_or(line.len());
    line[start..].split(|c| c == ',' || c == '}').next().unwrap_or("").to_string()
}
fn reply(id: &str, body: &str) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{{\"echo\":{body}}}}}").unwrap();
    out.flush().unwrap();
}
fn main() {
    let mut initialized = false;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let (id, method) = (field(&line, "id"), field(&line, "method"));
        match method.trim_matches('"') {
            "initialize" => { initialized = true; reply(&id, "\"init\""); }
            "morre" => std::process::exit(1),
            "lento" => { std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(400)); reply(&id, "\"lento\""); }); }
            "pronto" => reply(&id, if initialized { "true" } else { "false" }),
            "rapido" => reply(&id, "\"rapido\""),
            _ => {}
        }
    }
}
"#;

struct Relay {
    dir: PathBuf,
    cli: FakeCli,
    manager: std::sync::Arc<McpRelayManager>,
}

impl Relay {
    fn new(name: &str) -> Self {
        let dir = crate::test_dirs::temp_dir().join(format!("vokia-relay-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self { dir, cli: FakeCli::from_source(SERVER), manager: McpRelayManager::new() }
    }

    async fn session(&self) -> RelaySessionGuard {
        let config = StdioMcpServerConfig {
            name: "falso".to_string(),
            command: self.cli.program.to_string_lossy().into_owned(),
            args: Vec::new(),
            env: BTreeMap::new(),
            cwd: Some(self.dir.clone()),
        };
        self.manager.acquire_for_directory(&self.dir, None, vec![config], Locale::PtBr).await.unwrap()
    }
}

async fn post(session: &RelaySessionGuard, body: Value) -> (u16, Value) {
    let sent = reqwest::Client::new()
        .post(session.url_for("falso"))
        .bearer_auth(session.token())
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = sent.status().as_u16();
    (status, sent.json().await.unwrap_or(Value::Null))
}

fn request(method: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": {} })
}

#[test]
fn sessoes_com_o_mesmo_id_recebem_cada_uma_a_sua_resposta() {
    let relay = Relay::new("ids");
    run(async {
        let (first, second) = (relay.session().await, relay.session().await);
        let (slow, fast) = tokio::join!(post(&first, request("lento")), post(&second, request("rapido")));
        assert_eq!((slow.1["result"]["echo"].as_str(), slow.1["id"].as_i64()), (Some("lento"), Some(1)));
        assert_eq!((fast.1["result"]["echo"].as_str(), fast.1["id"].as_i64()), (Some("rapido"), Some(1)));
    });
}

#[test]
fn processo_refeito_recebe_a_apresentacao_de_novo_e_o_laco_de_quedas_tem_limite() {
    let relay = Relay::new("reinicio");
    run(async {
        let session = relay.session().await;
        assert_eq!(post(&session, request("initialize")).await.0, 200);
        assert_eq!(post(&session, json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await.0, 202);
        for _ in 0..2 {
            assert_eq!(post(&session, request("morre")).await.0, 502, "a queda vira erro, sem esperar o prazo");
            let ready = post(&session, request("pronto")).await;
            assert_eq!(ready.1["result"]["echo"], true, "{ready:?}");
        }
        post(&session, request("morre")).await;
        let blocked = post(&session, request("pronto")).await;
        assert_eq!(blocked.0, 502, "{blocked:?}");
        assert!(blocked.1["error"]["message"].as_str().unwrap().contains("falso"), "{blocked:?}");
    });
}
