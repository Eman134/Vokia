use std::path::PathBuf;

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, World};
use crate::commands::ephemeral::send_ephemeral_turn;
use crate::db::{EphemeralRoom, NewEphemeralRoom, NewProject};
use crate::mcp::support::run;
use crate::providers::ProviderRegistry;

// Falhas cobertas: comando repetido, interno ou de outra pasta na lista; comando escondido atrás do rótulo do usuário,
// das instruções ou do histórico; comando sem texto deixando mensagem vazia; segunda mensagem sem a conversa anterior;
// sessão perdida travando a thread; comando do Codex indo como texto; caminho absoluto virando comando.

const PROVIDERS: [&str; 3] = ["claude", "opencode", "codex"];
const CLI: &str = include_str!("fixtures/provider-commands-cli.cjs");

struct Fake {
    world: World,
    dir: PathBuf,
    project: i64,
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.world.app.state::<crate::state::AppState>().sessions.adapters().shutdown_all();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Fake {
    fn new(provider: &str) -> Self {
        let world = world();
        world.app.manage(crate::mcp::McpState::start(world.app.handle().clone()));
        let dir = crate::test_dirs::temp_dir().join(format!("vokia-comandos-{provider}-{}", crate::mcp::random_hex(4).unwrap()));
        let folder = dir.join("pasta-do-projeto");
        std::fs::create_dir_all(&folder).unwrap();
        let script = dir.join("cli.cjs");
        std::fs::write(&script, CLI).unwrap();
        let registry = world.app.state::<ProviderRegistry>();
        let mut config = registry.get(provider).unwrap();
        config.default_command = format!("node '{}'", script.display());
        registry.save_provider(config).unwrap();
        let project = world
            .db()
            .insert_project(&NewProject {
                name: "Comandos",
                symbol: "folder",
                description: "",
                path: &folder.to_string_lossy(),
                origin_kind: "folder",
                origin_repo: None,
            })
            .unwrap()
            .id;
        Self { world, dir, project }
    }

    fn list(&self, provider: &str) -> Vec<Value> {
        let argo = self.world.agent("argo", "Argo", self.project);
        let outcome = self.world.command(&argo, "list_provider_commands", json!({ "id": provider }));
        assert!(!outcome.is_error, "{}", outcome.text);
        serde_json::from_str(&outcome.text).expect("lista JSON")
    }

    fn room(&self, provider: &str) -> EphemeralRoom {
        self.world
            .db()
            .create_ephemeral_room(&NewEphemeralRoom {
                kind: "chat".to_string(),
                title: "Nova thread".to_string(),
                project_id: Some(self.project),
                members: Vec::new(),
                instructions: "INSTRUCOES_DA_SALA".to_string(),
                auto_cleanup_hours: None,
                is_temporary: true,
                provider_id: Some(provider.to_string()),
                model: Some("modelo".to_string()),
                reasoning_effort: None,
            })
            .unwrap()
    }

    fn send(&self, room: &EphemeralRoom, text: &str) -> Result<String, String> {
        let app = self.world.app.handle().clone();
        let result = run(send_ephemeral_turn(app, room.id.clone(), text.to_string(), None, None)).expect("turno executado");
        assert_eq!(result.user_message.text, text);
        result.error.map_or_else(|| Ok(result.assistant_message.expect("resposta").text), Err)
    }

    fn received(&self) -> Vec<Value> {
        let log = std::fs::read_to_string(self.dir.join("log")).unwrap_or_default();
        log.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    }
}

fn names(commands: &[Value]) -> Vec<&str> {
    commands.iter().map(|command| command["name"].as_str().unwrap()).collect()
}

#[test]
fn lista_os_comandos_do_provedor_na_pasta_do_projeto() {
    for provider in PROVIDERS {
        let commands = Fake::new(provider).list(provider);
        let expected: &[&str] = if provider == "codex" {
            &["review", "compact", "init", "pdf"]
        } else {
            &["compact", "plugin:usage"]
        };
        assert_eq!(names(&commands), expected, "{provider}");
        assert_eq!(commands.last().unwrap()["description"], "cwd pasta-do-projeto", "{provider}");
        assert!(commands[0]["argumentHint"].is_string(), "{provider}");
    }
}

#[test]
fn comando_chega_cru_e_a_conversa_continua_na_mesma_sessao() {
    for provider in ["claude", "opencode"] {
        let fake = Fake::new(provider);
        let room = fake.room(provider);

        fake.send(&room, "primeira pergunta").unwrap();
        let done = fake.send(&room, "/compact foco no login").unwrap();
        fake.send(&room, "/usr/bin/node falhou").unwrap();

        assert!(done.contains("/compact"), "{provider}: comando sem texto precisa de aviso: {done:?}");
        let received = fake.received();
        assert_eq!(received.len(), 3, "{provider}: {received:?}");
        assert_eq!(received[0]["resume"], Value::Null, "{provider}");
        assert_eq!(received[1], json!({ "text": "/compact foco no login", "resume": "sessao-1" }), "{provider}");
        assert_eq!(received[2]["resume"], "sessao-1", "{provider}");
        let path_message = received[2]["text"].as_str().unwrap();
        assert!(!path_message.starts_with('/') && !path_message.contains("INSTRUCOES_DA_SALA"), "{provider}: {path_message}");
    }
}

#[test]
fn comando_na_primeira_mensagem_nao_tira_o_contexto_da_seguinte() {
    let fake = Fake::new("opencode");
    let room = fake.room("opencode");

    assert_eq!(fake.send(&room, "/plugin:usage").unwrap(), "eco /plugin:usage");
    fake.send(&room, "continue").unwrap();

    let received = fake.received();
    assert_eq!(received[0]["text"], "/plugin:usage");
    let next = received[1]["text"].as_str().unwrap();
    assert!(next.contains("INSTRUCOES_DA_SALA") && next.contains("eco /plugin:usage"), "{next}");
}

#[test]
fn sessao_que_nao_abre_mais_recomeca_com_o_historico() {
    let fake = Fake::new("opencode");
    let room = fake.room("opencode");
    fake.send(&room, "primeira pergunta").unwrap();
    std::fs::write(fake.dir.join("perdida"), "").unwrap();

    fake.send(&room, "segunda pergunta").unwrap();

    let last = fake.received().pop().unwrap();
    let text = last["text"].as_str().unwrap();
    assert_eq!(last["resume"], Value::Null);
    assert!(text.contains("primeira pergunta") && text.contains("segunda pergunta"), "{text}");
}

#[test]
fn comandos_do_codex_usam_a_chamada_nativa_na_mesma_thread() {
    let fake = Fake::new("codex");
    let room = fake.room("codex");

    fake.send(&room, "primeira pergunta").unwrap();
    for text in ["/review", "/review só o login", "/pdf relatorio", "/compact"] {
        fake.send(&room, text).unwrap();
    }
    let unknown = fake.send(&room, "/naoexiste").unwrap_err();

    assert!(unknown.contains("/naoexiste"), "{unknown}");
    let received = fake.received();
    assert_eq!(received.len(), 5, "nada arquivado nem enviado como texto: {received:?}");
    assert_eq!(received[1]["target"]["type"], "uncommittedChanges");
    assert_eq!(received[2]["target"], json!({ "type": "custom", "instructions": "só o login" }));
    assert_eq!(received[3]["input"][0]["text"], "$pdf relatorio");
    assert_eq!(received[3]["input"][1], json!({ "type": "skill", "name": "pdf", "path": "/skills/pdf" }));
    assert_eq!(received[4]["method"], "thread/compact/start");
    assert!(received[1..].iter().all(|call| call["resume"] == "sessao-1"), "{received:?}");

    let messages = fake.world.db().list_ephemeral_messages(&room.id, 100).unwrap();
    let inputs: Vec<Value> = messages
        .iter()
        .filter_map(|message| message.usage.as_deref())
        .map(|usage| serde_json::from_str::<Value>(usage).unwrap()["inputTokens"].clone())
        .collect();
    assert_eq!(inputs, [100, 0, 0, 0, 0], "o uso acumulado da thread não pode ser contado de novo");
}
