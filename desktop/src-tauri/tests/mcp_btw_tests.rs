use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, Outcome, World};
use super::support::{run, send, Request};
use crate::agents::Agent;
use crate::commands::team::btw_context;
use crate::events::Speaker;
use crate::i18n::Locale;

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

const SETTING_APP_LANGUAGE: &str = "app_language";
const ANSWER: &str = "Resposta do agente";
const CARD: &str = "T1";
const OTHER_CARD: &str = "T2";
const IN_TASK: &str = "mensagem-da-task";
const IN_OTHER_TASK: &str = "mensagem-de-outra-task";
const IN_DIRECT_CHAT: &str = "mensagem-do-chat-direto";
const QUESTION: &str = "o que falta nesta task?";
const EN_EMPTY_QUESTION: &str = "Enter a question after /btw.";
const PT_EMPTY_QUESTION: &str = "Informe uma pergunta após /btw.";

struct FakeCli {
    dir: PathBuf,
    program: PathBuf,
}

impl FakeCli {
    // Um executável real: no Windows um .cmd não recebe a mensagem (com quebras de linha) como argumento.
    fn new(answer: &str) -> FakeCli {
        let dir = std::env::temp_dir().join(format!(
            "vokia-btw-cli-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).expect("pasta do CLI falso");
        let line = json!({ "type": "result", "subtype": "success", "result": answer, "is_error": false });
        let source = dir.join("fake_cli.rs");
        std::fs::write(
            &source,
            format!("fn main() {{ println!(\"{{}}\", {:?}); }}", line.to_string()),
        )
        .expect("fonte do CLI falso");
        let program = dir.join(format!("claude{}", std::env::consts::EXE_SUFFIX));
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

fn use_cli(world: &World, cli: &FakeCli) {
    world
        .app
        .state::<crate::state::AppState>()
        .set_cli(Ok(cli.program.clone()));
}

fn command(world: &World, who: &Caller, name: &str, arguments: Value) -> Outcome {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/call", "params": { "name": name, "arguments": arguments } });
    let reply = run(send(world.port, &Request::post(world.port, &who.token, body)));
    let json = reply.json();
    assert_eq!(reply.status, 200, "{}", reply.body);
    Outcome {
        is_error: json["result"]["isError"].as_bool().unwrap_or(false),
        text: json["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    }
}

fn say(world: &World, project: i64, item: Option<&str>, text: &str) {
    world
        .db()
        .insert_message(
            project,
            Speaker::User,
            Speaker::from(Agent::axiom()),
            text,
            1,
            None,
            item,
            None,
            None,
            None,
        )
        .expect("mensagem de teste");
}

fn thread(world: &World, project: i64, item: &str) -> Vec<(String, String)> {
    world
        .db()
        .list_item_messages(project, item, 50)
        .expect("thread")
        .into_iter()
        .map(|message| (message.from_agent, message.text))
        .collect()
}

fn with_cards(world: &World) -> (i64, Caller) {
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    world.create(&axiom, "Primeira");
    world.create(&axiom, "Segunda");
    (project, axiom)
}

// Falhas que o teste cobre: contexto da task vazando conversa de outra task ou do chat direto;
// btw sem task perdendo a conversa recente; resposta do card não ficando na thread; btw geral sujando
// a thread; erro de pergunta vazia fora do idioma configurado.

#[test]
fn contexto_com_item_usa_so_a_conversa_da_task() {
    let world = world();
    let (project, _) = with_cards(&world);
    say(&world, project, Some(CARD), IN_TASK);
    say(&world, project, Some(OTHER_CARD), IN_OTHER_TASK);
    say(&world, project, None, IN_DIRECT_CHAT);
    let app = world.app.handle();

    let context = btw_context(app, Locale::PtBr, project, Some(CARD), "axiom");

    assert!(context.contains(IN_TASK), "{context}");
    assert!(!context.contains(IN_OTHER_TASK), "{context}");
    assert!(!context.contains(IN_DIRECT_CHAT), "{context}");
    assert!(context.contains("[conversa da tarefa]"), "{context}");
}

#[test]
fn contexto_sem_item_mantem_a_conversa_recente_do_projeto() {
    let world = world();
    let (project, _) = with_cards(&world);
    say(&world, project, Some(CARD), IN_TASK);
    say(&world, project, None, IN_DIRECT_CHAT);

    let context = btw_context(world.app.handle(), Locale::EnUs, project, None, "axiom");

    assert!(context.contains(IN_TASK), "{context}");
    assert!(context.contains(IN_DIRECT_CHAT), "{context}");
    assert!(context.contains("[recent conversation]"), "{context}");
}

#[test]
fn ask_btw_com_item_grava_pergunta_e_resposta_na_thread_da_task() {
    let world = world();
    let (project, axiom) = with_cards(&world);
    let cli = FakeCli::new(ANSWER);
    use_cli(&world, &cli);

    let outcome = command(
        &world,
        &axiom,
        "ask_btw",
        json!({ "projectId": project, "agent": "ember", "itemId": CARD, "question": QUESTION }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    let reply: Value = serde_json::from_str(&outcome.text).expect("resposta em JSON");
    assert_eq!(reply["agent"], "ember");
    assert_eq!(reply["answer"], ANSWER);
    assert_eq!(
        thread(&world, project, CARD),
        [
            ("user".to_string(), format!("/btw {QUESTION}")),
            ("ember".to_string(), ANSWER.to_string()),
        ]
    );
    assert!(thread(&world, project, OTHER_CARD).is_empty());
}

#[test]
fn ask_btw_sem_item_responde_sem_gravar_na_conversa() {
    let world = world();
    let (project, axiom) = with_cards(&world);
    let cli = FakeCli::new(ANSWER);
    use_cli(&world, &cli);

    let outcome = command(
        &world,
        &axiom,
        "ask_btw",
        json!({ "projectId": project, "agent": "ember", "question": QUESTION }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(thread(&world, project, CARD).is_empty());
    assert!(world
        .db()
        .list_messages_for_review(project, 0, 10)
        .unwrap()
        .is_empty());
}

#[test]
fn ask_btw_com_pergunta_vazia_erra_no_idioma_configurado() {
    let world = world();
    let (project, axiom) = with_cards(&world);
    let cli = FakeCli::new(ANSWER);
    use_cli(&world, &cli);

    for (language, expected) in [("en-US", EN_EMPTY_QUESTION), ("pt-BR", PT_EMPTY_QUESTION)] {
        world
            .db()
            .save_setting(SETTING_APP_LANGUAGE, language)
            .expect("idioma");
        let outcome = command(
            &world,
            &axiom,
            "ask_btw",
            json!({ "projectId": project, "itemId": CARD, "question": "  " }),
        );
        assert!(outcome.is_error, "{}", outcome.text);
        assert!(outcome.text.contains(expected), "{language}: {}", outcome.text);
    }
    assert!(thread(&world, project, CARD).is_empty());
}
