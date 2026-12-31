// Falhas cobertas, em card e canal: mensagem que só entra na fila com o turno rodando; trecho não fechado antes dela;
// mensagem gravada no card ou canal errado; fim do turno repetindo o que já foi publicado; turno de outra conversa
// recebendo a mensagem; mensagem perdida quando o provedor não lê; e turno a mais do Claude deslocando a resposta
// do pedido seguinte; conversa ocupada mandando a próxima mensagem para uma réplica; e Parar apagando o que o agente
// já tinha respondido.
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{Listener, Manager};

use crate::db::{DbState, NewProject};
use crate::events::EVENT_NAME;
use crate::mcp::support::{build_app, remove_app_data, run, use_fake_provider, FakeCli};
use crate::state::AppState;

const AGENT: &str = "flint";
const TASK: &str = "TAREFA-LONGA";
const LATE_TASK: &str = "TAREFA-QUE-TERMINA";
const ENDLESS_TASK: &str = "TAREFA-SEM-FIM";
const AFTER_REPLY: &str = "Refazendo a parte final.";
const EMBER: &str = "ember";
const STEER: &str = "Mude de rumo";
const IGNORED_STEER: &str = "Mude de rumo IGNORE";
const PARTIAL: &str = "Lendo o projeto.";
const REPLY: &str = "Já vi, ajustando.";
const FINAL: &str = "Trabalho concluído.";
const OTHER: &str = "Resposta avulsa.";
const FIRST_RESULT: &str = "Terminei antes de ler.";
const SECOND_RESULT: &str = "Agora li a mensagem.";
const FAILING_TASK: &str = "TAREFA-QUE-FALHA";
const DYING_TASK: &str = "TAREFA-QUE-MORRE";
const FAILS_AFTER_STEER_TASK: &str = "TAREFA-REDIRECIONADA-QUE-QUEBRA";
const UNANSWERED_STEER_TASK: &str = "TAREFA-REDIRECIONADA-DUAS-VEZES";
const SECOND_STEER: &str = "E atualize o texto";
const RESUMED_MARK: &str = "Retomada de pedido";
const WAIT: Duration = Duration::from_secs(30);

#[path = "flow_restart_tests.rs"]
mod restart;

#[path = "flow_unfinished_tests.rs"]
mod unfinished;

// Um só executável para os três protocolos: o formato dos argumentos diz qual o app está falando.
const FAKE_CLI: &str = r##"use std::io::Write;

fn say(line: String) {
    println!("{line}");
    std::io::stdout().flush().unwrap();
}

fn read(lines: &mut std::io::Lines<std::io::StdinLock<'static>>) -> Option<String> {
    let line = lines.next()?.ok()?;
    let path = std::env::current_exe().unwrap().with_file_name("received.log");
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
    writeln!(log, "{line}").unwrap();
    Some(line)
}

fn id_of(line: &str) -> String {
    match line.find("\"id\":") {
        Some(at) => line[at + 5..].chars().take_while(|c| c.is_ascii_digit()).collect(),
        None => String::new(),
    }
}

fn text(body: &str) -> String {
    format!(r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"{body}"}}]}}}}"#)
}

fn tool(id: &str, file: &str) -> String {
    format!(r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"{id}","name":"Read","input":{{"file_path":"{file}"}}}}]}}}}"#)
}

fn done(id: &str) -> String {
    format!(r#"{{"type":"user","message":{{"content":[{{"type":"tool_result","tool_use_id":"{id}","content":"ok"}}]}}}}"#)
}

fn result(body: &str) -> String {
    format!(r#"{{"type":"result","subtype":"success","result":"{body}","is_error":false,"session_id":"s1","usage":{{"input_tokens":1,"output_tokens":1}}}}"#)
}

fn claude() {
    let mut lines = std::io::stdin().lines();
    while let Some(line) = read(&mut lines) {
        if line.contains("{RESUMED_MARK}") {
            say(result("{OTHER}"));
        } else if line.contains("{FAILING_TASK}") {
            say(text("{PARTIAL}"));
            std::thread::sleep(std::time::Duration::from_millis(1500));
            say(r#"{"type":"result","subtype":"error_during_execution","result":"falhou","is_error":true,"session_id":"s1"}"#.to_string());
        // O líder acordado pela falha cita o pedido no histórico: só o turno original espera a mensagem no meio.
        } else if line.contains("{FAILS_AFTER_STEER_TASK}") && !line.contains("mensagens_recentes") {
            say(text("{PARTIAL}"));
            if read(&mut lines).is_none() { return; }
            say(text("<user_reply>{REPLY}</user_reply>"));
            say(text("{AFTER_REPLY}"));
            std::thread::sleep(std::time::Duration::from_millis(500));
            say(r#"{"type":"result","subtype":"error_during_execution","result":"falhou","is_error":true,"session_id":"s1"}"#.to_string());
        } else if line.contains("{UNANSWERED_STEER_TASK}") && !line.contains("mensagens_recentes") {
            say(text("{PARTIAL}"));
            if read(&mut lines).is_none() { return; }
            say(text("<user_reply>{REPLY}</user_reply>"));
            say(text("{AFTER_REPLY}"));
            if read(&mut lines).is_none() { return; }
            std::thread::sleep(std::time::Duration::from_millis(500));
            say(r#"{"type":"result","subtype":"error_during_execution","result":"falhou","is_error":true,"session_id":"s1"}"#.to_string());
        } else if line.contains("{DYING_TASK}") {
            say(text("{PARTIAL}"));
            std::thread::sleep(std::time::Duration::from_secs(3));
            std::process::exit(1);
        } else if line.contains("{LATE_TASK}") {
            say(text("{PARTIAL}"));
            if read(&mut lines).is_none() { return; }
            say(result("{FIRST_RESULT}"));
            std::thread::sleep(std::time::Duration::from_millis(300));
            say(r#"{"type":"system","subtype":"init","session_id":"s1"}"#.to_string());
            say(text("{SECOND_RESULT}"));
            say(result("{SECOND_RESULT}"));
        } else if line.contains("{ENDLESS_TASK}") {
            say(text("{PARTIAL}"));
            if read(&mut lines).is_none() { return; }
            say(text("<user_reply>{REPLY}</user_reply>"));
            say(tool("t9", "parado.txt"));
            say(text("{AFTER_REPLY}"));
            read(&mut lines);
        } else if line.contains("{TASK}") {
            say(tool("t0", "antes.txt"));
            say(done("t0"));
            say(text("{PARTIAL}"));
            say(tool("t1", "durante.txt"));
            if read(&mut lines).is_none() { return; }
            say(done("t1"));
            say(text("<user_reply>{REPLY}</user_reply>"));
            say(tool("t2", "depois.txt"));
            say(done("t2"));
            say(result("{FINAL}"));
        } else {
            say(result("{OTHER}"));
        }
    }
}

fn codex() {
    let mut lines = std::io::stdin().lines();
    let mut count = 0;
    let mut held = String::new();
    let delta = |thread: &str, item: u32, body: &str| {
        say(format!(r#"{{"jsonrpc":"2.0","method":"item/agentMessage/delta","params":{{"threadId":"{thread}","turnId":"tu","itemId":"m{item}","delta":"{body}"}}}}"#));
    };
    let finish = |thread: &str| {
        say(format!(r#"{{"jsonrpc":"2.0","method":"turn/completed","params":{{"threadId":"{thread}","turn":{{"id":"tu","status":"completed"}}}}}}"#));
    };
    while let Some(line) = read(&mut lines) {
        let id = id_of(&line);
        if id.is_empty() { continue; }
        let answer = |result: &str| say(format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{result}}}"#));
        if line.contains("\"thread/start\"") || line.contains("\"thread/resume\"") {
            count += 1;
            answer(&format!(r#"{{"thread":{{"id":"thr{count}"}}}}"#));
        } else if line.contains("\"turn/start\"") {
            let thread = line.split("\"threadId\":\"").nth(1).and_then(|rest| rest.split('"').next()).unwrap_or_default().to_string();
            answer(r#"{"turn":{"id":"tu","status":"inProgress"}}"#);
            count += 1;
            if line.contains("{TASK}") {
                delta(&thread, count, "{PARTIAL}");
                held = thread;
            } else {
                delta(&thread, count, "{OTHER}");
                finish(&thread);
            }
        } else if line.contains("\"turn/steer\"") {
            answer(r#"{"turnId":"tu"}"#);
            count += 1;
            delta(&held, count, "<user_reply>{REPLY}</user_reply>");
            count += 1;
            delta(&held, count, "{FINAL}");
            finish(&held);
        } else {
            answer("{}");
        }
    }
}

fn acp() {
    let mut lines = std::io::stdin().lines();
    let mut held: Option<(String, String)> = None;
    let chunk = |session: &str, body: &str| {
        say(format!(r#"{{"jsonrpc":"2.0","method":"session/update","params":{{"sessionId":"{session}","update":{{"sessionUpdate":"agent_message_chunk","content":{{"type":"text","text":"{body}"}}}}}}}}"#));
    };
    let answer = |id: &str, result: &str| say(format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{result}}}"#));
    let end = r#"{"stopReason":"end_turn"}"#;
    while let Some(line) = read(&mut lines) {
        let id = id_of(&line);
        let prompt = line.contains("\"session/prompt\"");
        if line.contains("\"_session/steering\"") || (prompt && id.is_empty()) {
            let unread = line.contains("IGNORE");
            if !id.is_empty() {
                answer(&id, if unread { r#"{"unreadSteers":1}"# } else { "{}" });
            }
            if let Some((prompt_id, session)) = held.take() {
                if !unread {
                    chunk(&session, "<user_reply>{REPLY}</user_reply>");
                }
                chunk(&session, "{FINAL}");
                answer(&prompt_id, end);
            }
        } else if prompt {
            let session = line.split("\"sessionId\":\"").nth(1).and_then(|rest| rest.split('"').next()).unwrap_or_default().to_string();
            if line.contains("{TASK}") && !line.contains("IGNORE") {
                chunk(&session, "{PARTIAL}");
                held = Some((id, session));
            } else {
                chunk(&session, "{OTHER}");
                answer(&id, end);
            }
        } else if line.contains("\"session/new\"") {
            answer(&id, r#"{"sessionId":"s1"}"#);
        } else if line.contains("\"initialize\"") {
            answer(&id, r#"{"protocolVersion":1,"agentCapabilities":{}}"#);
        } else if !id.is_empty() {
            answer(&id, "{}");
        }
    }
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|arg| arg == "--version") {
        println!("1.0.0");
    } else if args.iter().any(|arg| arg == "app-server") {
        codex();
    } else if args.iter().any(|arg| ["acp", "--acp", "--experimental-acp"].contains(&arg.as_str())) {
        acp();
    } else {
        claude();
    }
}
"##;

fn fake_source() -> String {
    [
        ("{TASK}", TASK),
        ("{FAILING_TASK}", FAILING_TASK),
        ("{DYING_TASK}", DYING_TASK),
        ("{FAILS_AFTER_STEER_TASK}", FAILS_AFTER_STEER_TASK),
        ("{UNANSWERED_STEER_TASK}", UNANSWERED_STEER_TASK),
        ("{RESUMED_MARK}", RESUMED_MARK),
        ("{LATE_TASK}", LATE_TASK),
        ("{ENDLESS_TASK}", ENDLESS_TASK),
        ("{AFTER_REPLY}", AFTER_REPLY),
        ("{PARTIAL}", PARTIAL),
        ("{REPLY}", REPLY),
        ("{FINAL}", FINAL),
        ("{OTHER}", OTHER),
        ("{FIRST_RESULT}", FIRST_RESULT),
        ("{SECOND_RESULT}", SECOND_RESULT),
    ]
    .iter()
    .fold(FAKE_CLI.to_string(), |code, (mark, value)| code.replace(mark, value))
}

// Card ou canal em que a conversa acontece; sem nenhum, é o #geral.
#[derive(Clone, Default)]
struct Place {
    item_id: Option<String>,
    channel_id: Option<i64>,
}

struct World {
    app: tauri::App,
    dir: PathBuf,
    project: i64,
    cli: Arc<FakeCli>,
    live: Arc<Mutex<Vec<Value>>>,
    runs: AtomicU64,
}

impl Drop for World {
    fn drop(&mut self) {
        remove_app_data(&self.app);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn world(provider: &str) -> World {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-steer-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let app = build_app(&dir);
    let folder = dir.join("projeto");
    std::fs::create_dir_all(&folder).unwrap();
    let cli = Arc::new(FakeCli::from_source(&fake_source()));
    use_fake_provider(&app, provider, &cli.program);
    app.manage(crate::mcp::McpState::start(app.handle().clone()));
    let project = app
        .state::<DbState>()
        .require()
        .unwrap()
        .insert_project(&NewProject {
            name: "Base",
            symbol: "folder",
            description: "",
            path: &folder.to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .unwrap()
        .id;
    let live: Arc<Mutex<Vec<Value>>> = Arc::default();
    let sink = live.clone();
    app.handle().listen(EVENT_NAME, move |event| {
        let event: Value = serde_json::from_str(event.payload()).unwrap();
        if event["type"] == "agent-activity" || event["type"] == "agent-state" {
            sink.lock().unwrap().push(event);
        }
    });
    World { app, dir, project, cli, live, runs: AtomicU64::new(1) }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < WAIT, "não aconteceu: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl World {
    fn card(&self, title: &str) -> Place {
        let card = serde_json::from_value(json!({ "title": title, "origin": "usuario" })).unwrap();
        let db = self.app.state::<DbState>();
        let id = db.require().unwrap().create_card(self.project, &card).unwrap().id;
        Place { item_id: Some(id), channel_id: None }
    }

    fn channel(&self) -> Place {
        let db = self.app.state::<DbState>();
        let channel = db.require().unwrap().create_channel(self.project, "release", &[AGENT.to_string()]).unwrap();
        Place { item_id: None, channel_id: Some(channel.id) }
    }

    // O mesmo `send_request` da tela: com runId ele devolve assim que o turno começa.
    fn send(&self, place: &Place, text: &str, steer: bool) -> String {
        self.send_to(AGENT, place, text, steer)
    }

    fn send_to(&self, to: &str, place: &Place, text: &str, steer: bool) -> String {
        let arguments = json!({
            "projectId": self.project, "to": to, "text": text, "steer": steer, "userAuthored": true,
            "itemId": place.item_id, "channelId": place.channel_id,
            "runId": self.runs.fetch_add(1, Ordering::SeqCst),
        });
        let outcome = self.command("send_request", arguments);
        outcome.as_str().expect("desfecho").to_string()
    }

    fn command(&self, name: &str, arguments: Value) -> Value {
        let call = crate::commands::dispatcher::dispatch(self.app.handle(), None, name, arguments);
        run(call).expect("comando conhecido").expect("comando aceito")
    }

    // O que a tela pergunta antes de mandar: quem atende e se precisa esperar.
    fn target(&self, place: &Place) -> (String, bool) {
        let arguments = json!({
            "projectId": self.project, "to": EMBER, "itemId": place.item_id, "channelId": place.channel_id,
        });
        let target = self.command("request_target", arguments);
        (target["agent"].as_str().unwrap().to_string(), target["busy"].as_bool().unwrap())
    }

    fn stop(&self, place: &Place) {
        self.stop_agent(AGENT, place);
        self.wait_idle();
    }

    fn stop_agent(&self, agent: &str, place: &Place) {
        let arguments = json!({
            "projectId": self.project, "agent": agent, "itemId": place.item_id, "channelId": place.channel_id,
        });
        self.command("stop_agent_turn", arguments);
    }

    // Começa um turno e espera o agente já ter escrito o trecho parcial.
    fn start_turn(&self, place: &Place, task: &str) {
        self.start_turn_for(AGENT, place, task);
    }

    fn start_turn_for(&self, to: &str, place: &Place, task: &str) {
        self.live.lock().unwrap().clear();
        assert_eq!(self.send_to(to, place, task, false), "started");
        wait_until("o trecho parcial na tela", || self.live_texts().iter().any(|text| text.contains(PARTIAL)));
    }

    fn live_texts(&self) -> Vec<String> {
        let live = self.live.lock().unwrap();
        live.iter().filter_map(|event| event["activity"]["partialText"].as_str().map(str::to_string)).collect()
    }

    fn messages(&self, place: &Place) -> Vec<Value> {
        let channel = crate::db::anchored_channel(place.channel_id, place.item_id.as_deref());
        let db = self.app.state::<DbState>();
        db.require()
            .unwrap()
            .load_history(self.project)
            .unwrap()
            .iter()
            .map(|event| serde_json::to_value(event).unwrap())
            .filter(|event| event["type"] == "message")
            .filter(|event| event["itemId"].as_str() == place.item_id.as_deref() && event["channelId"].as_i64() == channel)
            .collect()
    }

    fn texts(&self, place: &Place) -> Vec<(String, String)> {
        let field = |event: &Value, name: &str| event[name].as_str().unwrap_or_default().to_string();
        self.messages(place).iter().map(|event| (field(event, "from"), field(event, "text"))).collect()
    }

    fn wait_idle(&self) {
        wait_until("o agente ficar livre", || self.app.state::<AppState>().flow.lock().unwrap().pending.is_empty());
    }

    fn received(&self) -> String {
        std::fs::read_to_string(self.cli.program.with_file_name("received.log")).unwrap_or_default()
    }

    // O ciclo completo: turno rodando, mensagem entregue, trecho fechado, agente segue e responde.
    fn steers(&self, place: &Place) {
        self.start_turn(place, TASK);
        assert_eq!(self.send(place, STEER, true), "steered");
        self.wait_idle();
        let expected = [("user", TASK), (AGENT, PARTIAL), ("user", STEER), (AGENT, FINAL)]
            .map(|(from, text)| (from.to_string(), text.to_string()));
        assert_eq!(self.texts(place), expected);
        assert_eq!(self.messages(place)[3]["activity"]["userReply"], REPLY, "{}", self.received());
    }
}

fn files_of(message: &Value) -> Vec<&str> {
    let tools = message["activity"]["tools"].as_array();
    tools.into_iter().flatten().filter_map(|tool| tool["target"].as_str()).collect()
}

#[test]
fn enviar_agora_no_claude_fecha_o_trecho_no_card_no_canal_e_no_geral() {
    let world = world("claude");
    for place in [world.card("Tela"), world.channel(), Place::default()] {
        world.steers(&place);
        let messages = world.messages(&place);
        assert!(files_of(&messages[1])[0].ends_with("antes.txt"), "{}", messages[1]);
        assert_eq!(files_of(&messages[1]).len(), 1, "ferramenta rodando segue no trecho novo");
        let after = files_of(&messages[3]);
        assert!(after.len() == 2 && after[0].ends_with("durante.txt") && after[1].ends_with("depois.txt"), "{after:?}");
    }
    assert!(world.received().contains("<user_reply></user_reply>"), "o agente recebe o prompt de steering");
}

#[test]
fn enviar_agora_no_codex_fecha_o_trecho_no_card_e_no_canal() {
    let world = world("codex");
    for place in [world.card("Tela"), world.channel()] {
        world.steers(&place);
    }
    assert!(world.received().contains("\"turn/steer\""));
}

#[test]
fn enviar_agora_no_acp_por_segundo_prompt_fecha_o_trecho_no_card_e_no_canal() {
    let world = world("gemini-cli");
    for place in [world.card("Tela"), world.channel()] {
        world.steers(&place);
    }
}

#[test]
fn enviar_agora_no_acp_com_metodo_proprio_fecha_o_trecho_no_card_e_no_canal() {
    let world = world("opencode");
    for place in [world.card("Tela"), world.channel()] {
        world.steers(&place);
    }
    assert!(world.received().contains("_session/steering"));
}

#[test]
fn mensagem_que_o_provedor_devolve_sem_ler_vira_o_proximo_pedido_sem_repetir_na_conversa() {
    let world = world("opencode");
    let place = world.card("Tela");
    world.start_turn(&place, TASK);
    assert_eq!(world.send(&place, IGNORED_STEER, true), "steered");
    world.wait_idle();
    let expected = [("user", TASK), (AGENT, PARTIAL), ("user", IGNORED_STEER), (AGENT, FINAL), (AGENT, OTHER)]
        .map(|(from, text)| (from.to_string(), text.to_string()));
    assert_eq!(world.texts(&place), expected);
}

#[test]
fn mensagem_para_outra_conversa_nao_entra_no_turno_e_fica_na_fila() {
    let world = world("claude");
    let (running, waiting) = (world.card("Rodando"), world.card("Esperando"));
    world.start_turn(&running, TASK);
    assert_eq!(world.send(&waiting, "Outro assunto", true), "queued");
    assert_eq!(world.texts(&running).len(), 1, "o turno do outro card não é interrompido");
    assert_eq!(world.send(&running, STEER, true), "steered");
    world.wait_idle();
    let expected = [("user", "Outro assunto"), (AGENT, OTHER)].map(|(from, text)| (from.to_string(), text.to_string()));
    assert_eq!(world.texts(&waiting), expected);
}

#[test]
fn mensagem_no_fim_do_turno_do_claude_nao_desloca_a_resposta_seguinte() {
    let world = world("claude");
    let place = world.channel();
    world.start_turn(&place, LATE_TASK);
    assert_eq!(world.send(&place, STEER, true), "steered");
    world.wait_idle();
    assert_eq!(world.texts(&place)[3], (AGENT.to_string(), format!("{FIRST_RESULT}\n\n{SECOND_RESULT}")));

    assert_eq!(world.send(&place, "Depois", false), "started");
    world.wait_idle();
    assert_eq!(world.texts(&place).last().unwrap(), &(AGENT.to_string(), OTHER.to_string()));
}

#[test]
fn conversa_com_turno_em_andamento_fica_ocupada_e_a_proxima_mensagem_nao_vai_para_uma_replica() {
    let world = world("claude");
    let places = [world.card("Tela"), world.channel(), Place::default()];
    let elsewhere = world.card("Outra");
    for place in places {
        world.live.lock().unwrap().clear();
        assert_eq!(world.send_to(EMBER, &place, TASK, false), "started");
        wait_until("o trecho parcial na tela", || world.live_texts().iter().any(|text| text.contains(PARTIAL)));

        assert_eq!(world.target(&place), (EMBER.to_string(), true));
        assert_eq!(world.target(&elsewhere), (format!("{EMBER}-2"), false), "outra conversa segue como antes");
        assert_eq!(world.send_to(EMBER, &place, "Mais uma", false), "queued");
        assert_eq!(world.send_to(EMBER, &place, STEER, true), "steered");
        world.wait_idle();

        let authors: Vec<String> = world.texts(&place).into_iter().map(|(from, _)| from).collect();
        assert!(authors.iter().all(|from| from == "user" || from == EMBER), "{authors:?}");
        assert_eq!(world.texts(&place).last().unwrap(), &(EMBER.to_string(), OTHER.to_string()));
        assert_eq!(world.target(&place), (EMBER.to_string(), false));
    }
}

#[test]
fn parar_mantem_na_conversa_o_que_o_agente_respondeu_no_card_no_canal_e_no_geral() {
    let world = world("claude");
    for place in [world.card("Tela"), world.channel(), Place::default()] {
        world.start_turn(&place, ENDLESS_TASK);
        assert_eq!(world.send(&place, STEER, true), "steered");
        wait_until("o texto depois da resposta", || world.live_texts().iter().any(|text| text.contains(AFTER_REPLY)));
        world.stop(&place);

        let messages = world.messages(&place);
        let expected = [("user", ENDLESS_TASK), (AGENT, PARTIAL), ("user", STEER), (AGENT, AFTER_REPLY)]
            .map(|(from, text)| (from.to_string(), text.to_string()));
        assert_eq!(world.texts(&place)[..4], expected);
        assert_eq!(messages[3]["activity"]["userReply"], REPLY);
        assert!(files_of(&messages[3])[0].ends_with("parado.txt"), "{}", messages[3]);
    }
}

#[test]
fn parar_sem_mensagem_no_meio_tambem_mantem_o_trecho_como_na_thread() {
    let world = world("claude");
    let place = world.card("Tela");
    world.start_turn(&place, ENDLESS_TASK);
    world.stop(&place);
    assert_eq!(world.texts(&place)[1], (AGENT.to_string(), PARTIAL.to_string()));
}
