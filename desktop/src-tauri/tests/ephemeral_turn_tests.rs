// Falhas cobertas: thread parando no primeiro limite em vez de passar ao provedor reserva; ramo paralelo que falha sumindo
// da conversa; parada que deixa rodar os ramos na fila; modo da thread valendo fora dela; thread rodando com mais
// permissão que o projeto; turno cortado perdendo o texto e as ferramentas do agente; retomada sem saber o que já foi feito;
// thread usando um perfil que a tela de Agentes não mostra; cadeia esgotada encerrando sem oferecer outro provedor;
// mensagem no meio do turno aparecendo antes do que o agente já tinha feito, repetindo ferramentas nos dois trechos ou
// perdendo a resposta curta; retomada esquecendo o que foi feito e pedido antes dela; anexo de thread apagado como rascunho na abertura seguinte; atividade da thread vazando para o projeto ou sem dono.
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{Listener, Manager};

use super::room_turn::{RoomMessage, RoomTurn};
use super::turn::{
    execute_ephemeral_turn, resume_ephemeral_turn, steer_ephemeral_turn_exec, SteerEphemeralTurnArgs,
};
use super::{
    EPHEMERAL_ACTIVITY_EVENT, EPHEMERAL_BRANCH_FINISHED_EVENT, EPHEMERAL_TURN_AGENT_EVENT,
    EPHEMERAL_USER_MESSAGE_EVENT,
};
use crate::agents::{Agent, AgentRegistry};
use crate::attachments;
use crate::db::{
    Db, DbState, EphemeralMember, EphemeralMessage, EphemeralRoom, ImportStrategy, NewEphemeralRoom, NewProject,
    EPHEMERAL_RUN_INTERRUPTED, SETTING_ACTIVE_LLM,
};
use crate::events::EVENT_NAME;
use crate::mcp::support::{build_app, run, use_fake_claude, FakeCli};
use crate::orchestrator::ephemeral_runtime::{restore_ephemeral_runtime, stop_ephemeral_turn};
use crate::orchestrator::{answer_decision, handle_request};
use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::providers::ProviderRegistry;
use crate::state::{AppState, RequestContext};

const LIMITED_MODEL: &str = "haiku";
const BACKUP_MODEL: &str = "opus";
const SLOW: &str = "MARCA_LENTO";
const BROKEN: &str = "MARCA_QUEBRADO";
// Escreve e usa uma ferramenta antes de travar; só na primeira chamada, para a retomada poder terminar.
const PARTIAL: &str = "MARCA_PARCIAL";
const PARTIAL_TEXT: &str = "Vou ler o arquivo antes";
const PARTIAL_FILE: &str = "notas.txt";
const ANSWER: &str = "Resposta da CLI";
// Usa uma ferramenta e responde sem travar.
const ACTIVE: &str = "MARCA_ATIVO";
// Aguarda uma segunda linha no stdin (steer) antes de responder.
const STEERABLE: &str = "MARCA_STEER";
const STEER_REPLY: &str = "Não estou travado, falta um teste";
// Recebe a mensagem, responde e trava, para o turno poder ser parado.
const STEERED_SLOW: &str = "MARCA_STEER_LENTO";
// Informa uma sessão cujo contexto já passou do limite de rotação.
const HEAVY: &str = "MARCA_PESADO";
const HEAVY_TOKENS: u64 = 160_000;
// Responde com o título da thread na primeira linha.
const TITLED: &str = "MARCA_TITULO";
const TITLED_REPLY: &str = "Revisar notas do projeto";
// Delega ao Lumen na primeira chamada e conclui ao receber o retorno dos agentes delegados.
const DELEGATES_LUMEN: &str = "MARCA_DELEGA_LUMEN";
const SUB_DONE: &str = "Argo consolidou após retorno do Lumen.";
const BRANCHES: usize = 10;
const SLOTS: usize = 8;
const STOP_DEADLINE: Duration = Duration::from_secs(40);

#[path = "ephemeral_naming_tests.rs"]
mod naming;

struct World {
    app: tauri::App,
    dir: PathBuf,
    project: i64,
    _cli: FakeCli,
    log: PathBuf,
}

impl Drop for World {
    fn drop(&mut self) {
        crate::mcp::support::remove_app_data(&self.app);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

// A CLI falsa registra cada chamada e reage aos argumentos: modelo no limite, agente lento ou agente quebrado.
fn cli_source(log: &std::path::Path) -> String {
    let ok = json!({ "type": "result", "subtype": "success", "result": ANSWER, "is_error": false,
        "usage": { "input_tokens": 1, "output_tokens": 1 } })
    .to_string();
    let limit = json!({ "type": "result", "is_error": true, "api_error_status": 429, "result": "You've hit your limit" }).to_string();
    let partial = json!({ "type": "assistant", "message": { "content": [
        { "type": "text", "text": PARTIAL_TEXT },
        { "type": "tool_use", "id": "t1", "name": "Read", "input": { "file_path": PARTIAL_FILE } },
    ] } })
    .to_string();
    let tool = |id: &str, name: &str, file: &str| json!({ "type": "tool_use", "id": id, "name": name, "input": { "file_path": file } });
    let done = |id: &str| json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": "ok" }] } });
    let before = [json!({ "type": "assistant", "message": { "content": [tool("t0", "Read", "antes.txt")] } }), done("t0")]
        .map(|line| line.to_string())
        .join("\n");
    let after = [
        done("t1"),
        json!({ "type": "assistant", "message": { "content": [
            { "type": "text", "text": format!("<user_reply>{STEER_REPLY}</user_reply>") }, tool("t2", "Read", "depois.txt"),
        ] } }),
        done("t2"),
    ]
    .map(|line| line.to_string())
    .join("\n");
    let heavy = json!({ "type": "assistant", "session_id": "sessao-1", "message": {
        "id": "m1", "model": "opus", "content": [{ "type": "text", "text": ANSWER }],
        "usage": { "input_tokens": 10, "cache_read_input_tokens": HEAVY_TOKENS, "output_tokens": 5 }
    } })
    .to_string();
    let heavy_result = json!({ "type": "result", "subtype": "success", "result": ANSWER, "is_error": false, "session_id": "sessao-1",
        "usage": { "input_tokens": 10, "cache_read_input_tokens": HEAVY_TOKENS, "output_tokens": 5 } })
    .to_string();
    let titled = json!({ "type": "result", "subtype": "success", "result": format!("<thread_title>{TITLED_REPLY}</thread_title>\n{ANSWER}"),
        "is_error": false, "usage": { "input_tokens": 1, "output_tokens": 1 } })
    .to_string();
    let delegate_lumen = json!({ "type": "result", "subtype": "success",
        "result": "Deleguei a correção ao Lumen. Quando o Lumen retornar, finalizo.\n\n@Lumen: Corrija o isolamento de anexos por thread no composer.",
        "is_error": false, "usage": { "input_tokens": 1, "output_tokens": 1 } })
    .to_string();
    let sub_done = json!({ "type": "result", "subtype": "success", "result": SUB_DONE,
        "is_error": false, "usage": { "input_tokens": 1, "output_tokens": 1 } })
    .to_string();
    format!(
        r#"use std::io::Write;
fn main() {{
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let all = args.join(" ").replace('\n', " ").replace('\r', " ");
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open({log:?}).unwrap();
    writeln!(log, "{{all}}").unwrap();
    if all.contains({PARTIAL:?}) {{
        if std::fs::read_to_string({log:?}).unwrap().lines().count() == 1 {{
            println!("{{}}", {partial:?});
            std::thread::sleep(std::time::Duration::from_secs(120));
        }}
        let mut prompt = String::new();
        std::io::stdin().read_line(&mut prompt).unwrap();
        write!(log, "{{prompt}}").unwrap();
    }}
    if all.contains({ACTIVE:?}) {{ println!("{{}}", {partial:?}); }}
    if all.contains({STEERABLE:?}) {{
        let mut first = String::new();
        std::io::stdin().read_line(&mut first).unwrap();
        println!("{{}}\n{{}}", {before:?}, {partial:?});
        let mut steered = String::new();
        std::io::stdin().read_line(&mut steered).unwrap();
        write!(log, "{{steered}}").unwrap();
        println!("{{}}", {after:?});
        if all.contains({STEERED_SLOW:?}) {{ std::thread::sleep(std::time::Duration::from_secs(120)); }}
    }}
    if all.contains({HEAVY:?}) {{
        let mut prompt = String::new();
        std::io::stdin().read_line(&mut prompt).unwrap();
        write!(log, "{{prompt}}").unwrap();
        println!("{{}}\n{{}}", {heavy:?}, {heavy_result:?});
        return;
    }}
    // No Linux, sair sem ler a mensagem faz o app receber `Broken pipe` ao enviá-la.
    let consumed = [{PARTIAL:?}, {STEERABLE:?}, {DELEGATES_LUMEN:?}].iter().any(|flag| all.contains(flag));
    if !consumed {{ let _ = std::io::stdin().read_line(&mut String::new()); }}
    if all.contains({SLOW:?}) {{ std::thread::sleep(std::time::Duration::from_secs(120)); }}
    if all.contains({BROKEN:?}) {{ eprintln!("quebrou"); std::process::exit(3); }}
    let model = args.iter().position(|a| a == "--model").and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    if model == {LIMITED_MODEL:?} {{ println!("{{}}", {limit:?}); std::process::exit(1); }}
    if all.contains({TITLED:?}) {{ println!("{{}}", {titled:?}); return; }}
    if all.contains({DELEGATES_LUMEN:?}) {{
        let mut prompt = String::new();
        let _ = std::io::stdin().read_line(&mut prompt);
        if prompt.contains("Respostas dos agentes delegados") {{
            println!("{{}}", {sub_done:?});
        }} else {{
            println!("{{}}", {delegate_lumen:?});
        }}
        return;
    }}
    println!("{{}}", {ok:?});
}}
"#
    )
}

fn world() -> World {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-thread-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let app = build_app(&dir);
    let folder = dir.join("projeto");
    std::fs::create_dir_all(&folder).unwrap();
    let log = dir.join("cli.log");
    let cli = FakeCli::from_source(&cli_source(&log));
    use_fake_claude(&app, &cli.program);
    app.manage(crate::mcp::McpState::start(app.handle().clone()));
    let project = db(&app)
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
    World { app, dir, project, _cli: cli, log }
}

fn db(app: &tauri::App) -> &Db {
    app.state::<DbState>().inner().db().expect("banco de teste")
}

impl World {
    // O mesmo cadastro da tela de Agentes, que é o que vale para a equipe e para as threads.
    fn agent(&self, slug: &str, model: &str, instructions: &str) {
        self.save_agent(slug, model, json!([{ "cli": "claude", "model": BACKUP_MODEL }]), instructions);
    }

    fn agent_without_backup(&self, slug: &str, model: &str) {
        self.save_agent(slug, model, json!([]), "");
    }

    fn save_agent(&self, slug: &str, model: &str, fallback: Value, instructions: &str) {
        let draft = serde_json::from_value(json!({
            "name": slug, "role": "Dev", "avatar": slug, "cli": "claude", "model": model,
            "followDefaultLlm": false, "fallback": fallback, "command": "",
        }))
        .unwrap();
        let registry = self.app.state::<AgentRegistry>();
        let providers = self.app.state::<ProviderRegistry>();
        let saved = match registry.team().unwrap().named(slug) {
            Some(id) => registry.update(&id, &draft, &providers).unwrap(),
            None => registry.create(&draft, &providers).unwrap(),
        };
        registry.set_instructions(&saved.id, instructions).unwrap();
    }

    fn project_profile(&self, slug: &str, model: &str) {
        let bundle = json!({ "schema": "vokia/agent@1", "payload": {
            "slug": slug, "name": slug, "cli": "claude", "model": model, "followDefaultLlm": false,
        } });
        db(&self.app)
            .apply_import_bundle(self.project, &bundle.to_string(), ImportStrategy::Overwrite)
            .unwrap();
    }

    fn room(&self, members: &[&str]) -> EphemeralRoom {
        let members = members
            .iter()
            .map(|id| EphemeralMember {
                project_id: Some(self.project),
                agent_id: id.to_string(),
                agent_name: Some(id.to_string()),
                avatar: None,
            })
            .collect();
        db(&self.app)
            .create_ephemeral_room(&NewEphemeralRoom {
                kind: "chat".to_string(),
                title: "Assunto".to_string(),
                project_id: Some(self.project),
                members,
                instructions: String::new(),
                auto_cleanup_hours: None,
                is_temporary: true,
                provider_id: None,
                model: None,
                reasoning_effort: None,
            })
            .unwrap()
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_string).collect()
    }

    // Sem as sondagens de versão da CLI.
    fn turns(&self) -> Vec<String> {
        self.calls().into_iter().filter(|call| call.contains("--model ")).collect()
    }

    fn replies(&self, room: &EphemeralRoom) -> Vec<(String, String)> {
        db(&self.app)
            .list_ephemeral_messages(&room.id, 100)
            .unwrap()
            .into_iter()
            .filter(|message| message.to_agent == "user")
            .map(|message| (message.from_agent, message.text))
            .collect()
    }

    fn mode(&self, origin: &ExecutionOrigin) -> ExecutionMode {
        self.app.state::<AppState>().permissions.mode(self.app.handle(), origin)
    }
}

fn message(room: &EphemeralRoom, text: &str) -> RoomMessage {
    RoomMessage { room_id: room.id.clone(), text: text.to_string(), prompt: None, cwd_override: None, recorded: false }
}

#[test]
fn fim_do_turno_identifica_o_mesmo_turno_do_retorno_do_envio() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, "");
    let room = world.room(&["flint"]);
    let finished = record(&world.app, super::EPHEMERAL_TURN_FINISHED_EVENT);

    let returned: Vec<Value> = ["@flint primeiro", "@flint segundo"]
        .into_iter()
        .map(|text| {
            let result = run(execute_ephemeral_turn(world.app.handle(), message(&room, text), None)).unwrap();
            serde_json::to_value(result).unwrap()["turnId"].clone()
        })
        .collect();

    let announced: Vec<Value> = finished.lock().unwrap().iter().map(|event| event["turnId"].clone()).collect();
    assert!(returned.iter().all(Value::is_string), "{returned:?}");
    assert_eq!(announced, returned);
    assert_ne!(returned[0], returned[1], "cada envio é um turno");
}

#[test]
fn thread_no_limite_passa_ao_provedor_reserva_e_registra_o_desvio() {
    let world = world();
    world.agent("flint", LIMITED_MODEL, "");
    let room = world.room(&["flint"]);

    let result = run(execute_ephemeral_turn(world.app.handle(), message(&room, "@flint revise o texto"), None)).unwrap();

    assert_eq!(result.error, None);
    assert_eq!(world.replies(&room), [("flint".to_string(), ANSWER.to_string())]);
    let models: Vec<bool> = world.calls().iter().map(|call| call.contains(&format!("--model {BACKUP_MODEL}"))).collect();
    assert_eq!(models, [false, true], "tenta o modelo do agente e depois o reserva");
    let overrides = world.app.state::<AppState>().temporary_overrides.lock().unwrap().len();
    assert_eq!(overrides, 1, "o reserva fica registrado como na equipe");
}

#[test]
fn thread_cara_recomeca_numa_sessao_nova_com_o_historico_e_avisa() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, HEAVY);
    let room = world.room(&["flint"]);
    let handle = world.app.handle();

    for text in ["@flint anote a senha do cofre: 4711", "@flint continue"] {
        let result = run(execute_ephemeral_turn(handle, message(&room, text), None)).unwrap();
        assert_eq!(result.error, None);
    }

    let log = std::fs::read_to_string(&world.log).unwrap();
    assert!(!log.contains("--resume"), "a segunda chamada abre sessão nova: {log}");
    let last_prompt = log.lines().last().unwrap();
    assert!(last_prompt.contains("4711"), "o histórico vai na abertura: {last_prompt}");
    let usages: Vec<Value> = db(&world.app)
        .list_ephemeral_messages(&room.id, 100)
        .unwrap()
        .into_iter()
        .filter(|message| message.from_agent == "flint")
        .map(|message| serde_json::from_str(message.usage.as_deref().unwrap_or("null")).unwrap())
        .collect();
    assert_eq!(usages[0]["compactedFrom"], Value::Null);
    assert_eq!(usages[1]["compactedFrom"], HEAVY_TOKENS + 10, "{usages:?}");
}

#[test]
fn ramo_paralelo_que_falha_aparece_na_thread_e_na_sintese() {
    let world = world();
    world.agent("lumen", BACKUP_MODEL, "");
    world.agent("flint", BACKUP_MODEL, BROKEN);
    let room = world.room(&["ember", "lumen", "flint"]);
    let mut turn = RoomTurn::open(world.app.handle(), db(&world.app), &message(&room, "compare as opções")).unwrap();

    let work = ["lumen", "flint"].map(|agent| (agent.to_string(), "Analise a opção".to_string())).to_vec();
    let replies = run(turn.run_parallel_delegations(work)).unwrap();

    assert_eq!(replies.len(), 2, "a síntese recebe os dois: {replies:?}");
    let shown = world.replies(&room);
    let failed = shown.iter().find(|(agent, _)| agent == "flint").expect("a falha aparece na thread");
    assert!(failed.1.contains("não conseguiu responder"), "{failed:?}");
    assert!(shown.contains(&("lumen".to_string(), ANSWER.to_string())), "{shown:?}");
}

#[test]
fn erro_do_turno_fica_gravado_ate_um_turno_dar_certo() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, BROKEN);
    let room = world.room(&["flint"]);
    let handle = world.app.handle();
    let saved = || db(&world.app).list_ephemeral_room_errors().unwrap();

    let failed = run(execute_ephemeral_turn(handle, message(&room, "@flint revise"), None)).unwrap();
    let error = failed.error.expect("o turno quebrado devolve o erro");
    assert_eq!(saved().iter().map(|e| (&e.room_id, &e.message)).collect::<Vec<_>>(), [(&room.id, &error)]);

    world.agent("flint", BACKUP_MODEL, "");
    let done = run(execute_ephemeral_turn(handle, message(&room, "@flint de novo"), None)).unwrap();
    assert_eq!(done.error, None);
    assert!(saved().is_empty());
}

fn record(app: &tauri::App, event: &str) -> Arc<Mutex<Vec<Value>>> {
    let seen: Arc<Mutex<Vec<Value>>> = Arc::default();
    let sink = seen.clone();
    app.handle().listen(event, move |event| sink.lock().unwrap().push(serde_json::from_str(event.payload()).unwrap()));
    seen
}

#[test]
fn atividade_da_thread_diz_de_quem_e_e_nao_aparece_no_projeto() {
    let world = world();
    for agent in ["lumen", "flint"] {
        world.agent(agent, BACKUP_MODEL, ACTIVE);
    }
    let room = world.room(&["ember", "lumen", "flint"]);
    let project_events = record(&world.app, EVENT_NAME);
    let activity = record(&world.app, EPHEMERAL_ACTIVITY_EVENT);
    let speaking = record(&world.app, EPHEMERAL_TURN_AGENT_EVENT);
    let finished = record(&world.app, EPHEMERAL_BRANCH_FINISHED_EVENT);
    let mut turn = RoomTurn::open(world.app.handle(), db(&world.app), &message(&room, "comparem")).unwrap();

    let work = ["lumen", "flint"].map(|agent| (agent.to_string(), "Analise".to_string())).to_vec();
    run(turn.run_parallel_delegations(work)).unwrap();

    let agents = |events: &Arc<Mutex<Vec<Value>>>| -> BTreeSet<String> {
        let events = events.lock().unwrap();
        assert!(events.iter().all(|event| event["roomId"] == room.id.as_str()), "{events:?}");
        events.iter().map(|event| event["agentId"].as_str().unwrap().to_string()).collect()
    };
    let both = BTreeSet::from(["flint".to_string(), "lumen".to_string()]);
    assert_eq!(agents(&activity), both);
    assert_eq!(agents(&speaking), both);
    assert_eq!(agents(&finished), both);
    assert!(speaking.lock().unwrap().iter().all(|event| event["branch"] == true));
    let leaked: Vec<Value> = project_events
        .lock()
        .unwrap()
        .iter()
        .filter(|event| {
            ["agent-state", "agent-activity", "agent-children", "console-line", "turn-plan-updated", "message"]
                .contains(&event["type"].as_str().unwrap())
        })
        .cloned()
        .collect();
    assert!(leaked.is_empty(), "{leaked:?}");
}

#[test]
fn parar_a_thread_encerra_os_ramos_em_curso_e_nao_inicia_os_da_fila() {
    let world = world();
    let agents: Vec<String> = (0..BRANCHES).map(|n| format!("lento{n}")).collect();
    for agent in &agents {
        world.agent(agent, BACKUP_MODEL, SLOW);
    }
    let room = world.room(&agents.iter().map(String::as_str).collect::<Vec<_>>());
    let mut turn = RoomTurn::open(world.app.handle(), db(&world.app), &message(&room, "comecem")).unwrap();
    let log = world.log.clone();
    let room_id = room.id.clone();
    let stopper = std::thread::spawn(move || {
        let waited = Instant::now();
        while std::fs::read_to_string(&log).unwrap_or_default().lines().count() < SLOTS {
            assert!(waited.elapsed() < STOP_DEADLINE, "os ramos deveriam começar");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(stop_ephemeral_turn(&room_id), "havia um turno em andamento");
    });

    let started = Instant::now();
    let work = agents.iter().map(|agent| (agent.clone(), "Analise".to_string())).collect();
    let replies = run(turn.run_parallel_delegations(work)).unwrap();
    stopper.join().unwrap();

    assert!(replies.is_empty(), "{replies:?}");
    assert_eq!(world.calls().len(), SLOTS, "os ramos na fila não podem começar depois da parada");
    assert!(started.elapsed() < STOP_DEADLINE, "a parada não espera a CLI terminar");
    assert!(!stop_ephemeral_turn("sala-parada"), "sem turno não há o que parar");
}

#[test]
fn bypass_da_thread_vale_so_nela() {
    let world = world();
    world.agent("lumen", BACKUP_MODEL, "");
    let (room, other) = (world.room(&["lumen"]), world.room(&["lumen"]));

    run(execute_ephemeral_turn(world.app.handle(), message(&room, "@lumen oi"), Some(ExecutionMode::Bypass))).unwrap();

    let project = world.project;
    assert_eq!(world.mode(&ExecutionOrigin::room(project, &room.id)), ExecutionMode::Bypass);
    let outside = [
        ExecutionOrigin::project(project),
        ExecutionOrigin::room(project, &other.id),
        ExecutionOrigin { channel_id: Some(0), ..ExecutionOrigin::project(project) },
        ExecutionOrigin { item_id: Some("T1".to_string()), ..ExecutionOrigin::project(project) },
    ];
    for origin in outside {
        assert_ne!(world.mode(&origin), ExecutionMode::Bypass, "{origin:?}");
    }
}

#[test]
fn o_modo_da_thread_define_as_ferramentas_e_o_terminal_fica_em_todos() {
    let world = world();
    world.agent("lumen", BACKUP_MODEL, "");
    let room = world.room(&["lumen"]);
    let modes = [
        (ExecutionMode::Planning, "Read,Glob,Grep"),
        (ExecutionMode::Manual, "Read,Edit,Write,Glob,Grep"),
        (ExecutionMode::Auto, "Read,Edit,Write,Glob,Grep"),
        (ExecutionMode::Bypass, "Read,Edit,Write,Glob,Grep"),
    ];

    for (mode, tools) in modes {
        let turn = message(&room, "@lumen faça o commit");
        let result = run(execute_ephemeral_turn(world.app.handle(), turn, Some(mode))).unwrap();
        assert_eq!(result.error, None, "{mode:?}");

        let calls = world.calls();
        let args: Vec<&str> = calls.last().expect("chamada da CLI").split(' ').collect();
        let value = |flag| args.iter().position(|arg| *arg == flag).map(|at| args[at + 1]).unwrap_or_default();
        assert_eq!(value("--tools"), tools, "{mode:?}");
        assert!(value("--allowedTools").contains("mcp__vokia__shell"), "{mode:?}");
    }
}

#[test]
fn modelo_direto_ignora_modo_economico_e_nao_passa_por_agentes() {
    let world = world();
    world.app.state::<AppState>().economy.restore(crate::orchestrator::economy::EconomyLevel::Economic, false);
    let room = db(&world.app)
        .create_ephemeral_room(&NewEphemeralRoom {
            kind: "chat".to_string(),
            title: "Nova thread".to_string(),
            project_id: Some(world.project),
            members: Vec::new(),
            instructions: String::new(),
            auto_cleanup_hours: None,
            is_temporary: true,
            provider_id: Some("claude".to_string()),
            model: Some("opus".to_string()),
            reasoning_effort: Some("medium".to_string()),
        })
        .unwrap();

    let result = run(execute_ephemeral_turn(
        world.app.handle(),
        message(&room, "@Argo responde direto"),
        None,
    ))
    .unwrap();
    assert_eq!(result.error, None);
    let calls = world.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].contains("--model opus"), "deveria manter exatamente o modelo opus: {}", calls[0]);
    let replies = world.replies(&room);
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].0, "claude");
}

impl World {
    fn send_in_background(&self, room: &EphemeralRoom) -> std::thread::JoinHandle<Result<super::EphemeralTurnResult, String>> {
        let (app, message) = (self.app.handle().clone(), message(room, "@flint revise as notas"));
        std::thread::spawn(move || run(execute_ephemeral_turn(&app, message, None)))
    }

    fn wait_for_saved_progress(&self, room: &EphemeralRoom) {
        let waited = Instant::now();
        loop {
            let progress = db(&self.app).ephemeral_progress(&room.id).unwrap();
            if progress.text.contains(PARTIAL_TEXT) && !progress.activity.tools.is_empty() {
                return;
            }
            assert!(waited.elapsed() < STOP_DEADLINE, "o progresso deveria ser gravado durante o turno");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn agent_messages(&self, room: &EphemeralRoom) -> Vec<EphemeralMessage> {
        let mut messages = db(&self.app).list_ephemeral_messages(&room.id, 100).unwrap();
        messages.retain(|message| message.from_agent != "user");
        messages
    }

    fn interrupted(&self) -> usize {
        db(&self.app).list_ephemeral_runs(EPHEMERAL_RUN_INTERRUPTED).unwrap().len()
    }
}

fn assert_partial(message: &EphemeralMessage) {
    assert_eq!((message.from_agent.as_str(), message.text.as_str()), ("flint", PARTIAL_TEXT));
    let activity: serde_json::Value = serde_json::from_str(message.activity.as_deref().unwrap()).unwrap();
    assert_eq!(activity["tools"][0]["name"], "Read");
    assert_eq!(activity["tools"][0]["status"], "failed", "ferramenta cortada não segue em andamento");
}

#[test]
fn turno_parado_guarda_o_que_o_agente_fez_e_a_retomada_continua_dali() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, PARTIAL);
    let room = world.room(&["flint"]);
    let turn = world.send_in_background(&room);
    world.wait_for_saved_progress(&room);

    assert!(stop_ephemeral_turn(&room.id));
    let stopped = turn.join().unwrap().unwrap();

    assert_eq!(stopped.error, None, "a interrupção tem aviso próprio, não é erro");
    let messages = world.agent_messages(&room);
    assert_eq!(messages.len(), 1);
    assert_partial(&messages[0]);
    assert_eq!(world.interrupted(), 1);

    let resumed = run(resume_ephemeral_turn(world.app.handle().clone(), room.id.clone())).unwrap();

    assert_eq!(resumed.error, None);
    assert_eq!(world.interrupted(), 0);
    let messages = world.agent_messages(&room);
    assert_eq!(messages.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), [PARTIAL_TEXT, ANSWER]);
    let prompt = world.calls().pop().unwrap();
    for known in [PARTIAL_TEXT, PARTIAL_FILE, "revise as notas"] {
        assert!(prompt.contains(known), "a retomada deveria citar {known}: {prompt}");
    }
}

#[test]
fn reabrir_o_app_mostra_uma_vez_o_que_o_turno_cortado_ja_tinha_feito() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, PARTIAL);
    let room = world.room(&["flint"]);
    let turn = world.send_in_background(&room);
    world.wait_for_saved_progress(&room);

    // Abrir o banco de novo é o que o app faz ao iniciar: o turno em andamento vira interrompido.
    drop(Db::open(&world.dir).unwrap());
    for _ in 0..2 {
        run(restore_ephemeral_runtime(world.app.handle().clone()));
    }

    let messages = world.agent_messages(&room);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert_partial(&messages[0]);
    assert_eq!(world.interrupted(), 1);
    stop_ephemeral_turn(&room.id);
    let _ = turn.join().unwrap();
}

#[test]
fn anexo_enviado_na_thread_sobrevive_a_abertura_do_app_enquanto_a_mensagem_existir() {
    let world = world();
    let room = world.room(&["flint"]);
    let (db, project) = (db(&world.app), world.project);
    let save = |name| attachments::save_bytes(db, &world.dir, project, name, b"imagem").unwrap();
    let (sent, draft) = (save("enviada.png"), save("rascunho.png"));
    let text = attachments::append_block("veja", std::slice::from_ref(&sent));
    db.append_ephemeral_message(&room.id, "user", "flint", &text, None, None).unwrap();
    let exists = |file: &attachments::Attachment| std::path::Path::new(&file.path).exists();

    attachments::purge_unsent(db, &world.dir).unwrap();
    assert!(exists(&sent), "a imagem da mensagem não é rascunho");
    assert!(!exists(&draft));

    attachments::purge_sent(db, &world.dir, project).unwrap();
    assert!(exists(&sent), "limpar a conversa da equipe não apaga imagem de thread");

    db.clear_ephemeral_messages(&room.id).unwrap();
    attachments::purge_sent(db, &world.dir, project).unwrap();
    assert!(!exists(&sent), "sem a mensagem, o anexo pode sair");
}

#[test]
fn historico_da_thread_traz_as_mensagens_mais_recentes() {
    let world = world();
    let room = world.room(&["flint"]);
    for n in 0..5 {
        db(&world.app).append_ephemeral_message(&room.id, "user", "flint", &n.to_string(), None, None).unwrap();
    }
    let recent = db(&world.app).list_ephemeral_messages(&room.id, 2).unwrap();
    assert_eq!(recent.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["3", "4"]);
}

#[test]
fn enviar_agora_com_mencao_entrega_para_instancia_rodando_e_ignora_agente_inativo() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, STEERABLE);
    let room = world.room(&["ember", "flint"]);
    let emitted = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = Arc::clone(&emitted);
    world.app.listen(EPHEMERAL_USER_MESSAGE_EVENT, move |event| {
        if let Ok(payload) = serde_json::from_str::<Value>(event.payload()) {
            if let Some(text) = payload.pointer("/userMessage/text").and_then(Value::as_str) {
                sink.lock().unwrap().push(text.to_string());
            }
        }
    });

    let app = world.app.handle().clone();
    let room_for_turn = room.clone();
    let turn = std::thread::spawn(move || {
        run(execute_ephemeral_turn(&app, message(&room_for_turn, "@flint trabalhe nisso"), None))
    });
    world.wait_for_saved_progress(&room);

    // Menção a um agente que NÃO está rodando não deve ser entregue à instância de outro agente.
    let wrong = steer_ephemeral_turn_exec(
        world.app.handle(),
        SteerEphemeralTurnArgs {
            room_id: room.id.clone(),
            text: "@ember está aí?".to_string(),
        },
    )
    .unwrap();
    assert!(!wrong.delivered, "não deve entregar menção a agente que não está rodando");
    assert_eq!(wrong.target_agent_id.as_deref(), Some("ember"));

    // Menção ao agente rodando entrega direto no stdin da instância ativa (e também funciona via dispatcher).
    let delivered = run(crate::commands::dispatcher::dispatch(
        world.app.handle(),
        None,
        "steer_ephemeral_turn",
        json!({ "roomId": room.id, "text": "Está travado? @flint" }),
    ))
    .unwrap()
    .unwrap();
    assert_eq!(delivered.get("delivered").and_then(Value::as_bool), Some(true));
    assert_eq!(delivered.get("targetAgentId").and_then(Value::as_str), Some("flint"));

    let finished = turn.join().unwrap().unwrap();
    assert_eq!(finished.error, None);
    let log_lines = world.calls();
    assert!(
        log_lines.iter().any(|line| line.contains("Está travado? @flint")),
        "a instância rodando deveria ter recebido a mensagem no stdin: {log_lines:?}"
    );
    let persisted: Vec<String> = db(&world.app)
        .list_ephemeral_messages(&room.id, 20)
        .unwrap()
        .into_iter()
        .filter(|m| m.from_agent == "user")
        .map(|m| m.text)
        .collect();
    assert!(
        persisted.iter().any(|t| t == "Está travado? @flint"),
        "a mensagem enviada agora deve ficar gravada na thread: {persisted:?}"
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if emitted.lock().unwrap().iter().any(|t| t == "Está travado? @flint") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "o evento ephemeral:user-message deve ser emitido ao entregar"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn activity_of(message: &EphemeralMessage) -> Value {
    serde_json::from_str(message.activity.as_deref().expect("mensagem com atividade")).unwrap()
}

fn files_of(activity: &Value) -> Vec<(&str, &str)> {
    let tools = activity["tools"].as_array().unwrap();
    tools.iter().map(|tool| (tool["target"].as_str().unwrap(), tool["status"].as_str().unwrap())).collect()
}

impl World {
    fn ask(&self, room: &EphemeralRoom, text: &str) {
        let args = json!({ "roomId": room.id, "text": text });
        let sent = run(crate::commands::dispatcher::dispatch(self.app.handle(), None, "steer_ephemeral_turn", args));
        assert_eq!(sent.unwrap().unwrap()["delivered"], true);
    }
}

#[test]
fn mensagem_no_meio_do_turno_fica_entre_o_resumo_e_a_continuacao() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, STEERABLE);
    let room = world.room(&["flint"]);
    let live = record(&world.app, EPHEMERAL_ACTIVITY_EVENT);
    let turn = world.send_in_background(&room);
    world.wait_for_saved_progress(&room);

    world.ask(&room, "@flint travou?");
    assert_eq!(turn.join().unwrap().unwrap().error, None);

    let messages = db(&world.app).list_ephemeral_messages(&room.id, 100).unwrap();
    let shown: Vec<_> = messages.iter().map(|m| (m.from_agent.as_str(), m.text.as_str())).collect();
    assert_eq!(
        shown,
        [("user", "@flint revise as notas"), ("flint", PARTIAL_TEXT), ("user", "@flint travou?"), ("flint", ANSWER)]
    );
    assert_eq!(files_of(&activity_of(&messages[1])), [("antes.txt", "ok")], "o resumo só tem o que terminou");
    let last = activity_of(&messages[3]);
    assert_eq!(files_of(&last), [(PARTIAL_FILE, "ok"), ("depois.txt", "ok")], "o trecho novo não repete o resumo");
    assert_eq!(last["userReply"], STEER_REPLY);
    let live = live.lock().unwrap();
    assert!(live.iter().any(|event| event["activity"]["userReply"] == STEER_REPLY), "a resposta aparece ao vivo");
    let split = live.iter().find(|event| files_of(&event["activity"]) == [(PARTIAL_FILE, "running")]);
    assert!(split.is_some(), "o que ainda roda segue no trecho novo: {live:?}");
}

#[test]
fn retomada_depois_de_mensagem_no_meio_lembra_dos_dois_trechos() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, &format!("{STEERABLE} {STEERED_SLOW}"));
    let room = world.room(&["flint"]);
    let turn = world.send_in_background(&room);
    world.wait_for_saved_progress(&room);
    world.ask(&room, "@flint inclua o rodapé");
    let waited = Instant::now();
    while db(&world.app).ephemeral_progress(&room.id).unwrap().activity.tools.len() < 2 {
        assert!(waited.elapsed() < STOP_DEADLINE, "o trecho novo deveria ser gravado");
        std::thread::sleep(Duration::from_millis(50));
    }

    assert!(stop_ephemeral_turn(&room.id));
    turn.join().unwrap().unwrap();

    let messages = world.agent_messages(&room);
    assert_eq!(messages.len(), 2, "o resumo não se repete na interrupção: {messages:?}");
    let db = db(&world.app);
    let run_state = db.list_ephemeral_runs(EPHEMERAL_RUN_INTERRUPTED).unwrap().remove(0);
    let history = db.list_ephemeral_messages(&room.id, 100).unwrap();
    let last = db.ephemeral_progress(&room.id).unwrap();
    let (request, progress) = crate::orchestrator::ephemeral_progress::whole_turn(&history, &run_state, last);
    assert!(request.contains("revise as notas") && request.contains("inclua o rodapé"), "{request}");
    let files: Vec<_> = progress.activity.tools.iter().map(|tool| tool.target.as_str()).collect();
    assert_eq!(files, ["antes.txt", PARTIAL_FILE, "depois.txt"]);
}

struct Asked {
    id: u64,
    agent: Agent,
    room_id: Option<String>,
    options: Vec<String>,
}

impl World {
    fn main_provider_model(&self, model: &str) {
        let target = json!({ "cli": "claude", "model": model }).to_string();
        db(&self.app).save_setting(SETTING_ACTIVE_LLM, &target).unwrap();
    }

    fn pending_decision(&self) -> Option<Asked> {
        let state = self.app.state::<AppState>();
        let decisions = state.decisions.lock().unwrap();
        decisions.iter().next().map(|(id, decision)| Asked {
            id: *id,
            agent: decision.agent.clone(),
            room_id: decision.room_id.clone(),
            options: decision.options.clone(),
        })
    }

    fn answer(&self, id: u64, answer: &str) {
        let state = self.app.state::<AppState>();
        run(answer_decision(self.app.handle(), &state, id, answer)).unwrap();
    }

    fn accept_switch(&self) {
        let decision = self.pending_decision().expect("pergunta se continua em outro provedor");
        let option = decision.options.iter().find(|option| option.contains(BACKUP_MODEL));
        let option = option.unwrap_or_else(|| panic!("o provedor principal é oferecido: {:?}", decision.options));
        self.answer(decision.id, option);
    }

    fn wait_for_call_with(&self, model: &str) {
        let waited = Instant::now();
        while !self.calls().iter().any(|call| call.contains(&format!("--model {model}"))) {
            assert!(waited.elapsed() < STOP_DEADLINE, "a resposta retomada não chamou {model}: {:?}", self.calls());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn wait_for_reply(&self, room: &EphemeralRoom) {
        let waited = Instant::now();
        while !self.replies(room).iter().any(|(_, text)| text == ANSWER) {
            assert!(waited.elapsed() < STOP_DEADLINE, "sem resposta: {:?}", self.replies(room));
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[test]
fn thread_usa_o_provedor_do_cadastro_de_agentes_e_nao_o_do_perfil_do_projeto() {
    let world = world();
    world.agent_without_backup("flint", BACKUP_MODEL);
    world.project_profile("flint", LIMITED_MODEL);
    let room = world.room(&["flint"]);

    let result = run(execute_ephemeral_turn(world.app.handle(), message(&room, "@flint oi"), None)).unwrap();

    assert_eq!(result.error, None);
    let calls = world.calls();
    assert!(calls.iter().all(|call| call.contains(&format!("--model {BACKUP_MODEL}"))), "{calls:?}");
}

#[test]
fn thread_sem_reserva_pergunta_antes_de_continuar_no_provedor_principal() {
    let world = world();
    world.agent_without_backup("flint", LIMITED_MODEL);
    world.main_provider_model(BACKUP_MODEL);
    let room = world.room(&["flint"]);
    let handle = world.app.handle();

    run(execute_ephemeral_turn(handle, message(&room, "@flint revise"), None)).unwrap();

    let decision = world.pending_decision().expect("pergunta se continua em outro provedor");
    assert_eq!(decision.room_id.as_deref(), Some(room.id.as_str()));
    assert_eq!(world.turns().len(), 1, "nada roda no outro provedor sem a resposta");

    // Recusada a troca, o pedido seguinte encontra a cadeia esgotada e pergunta de novo sem chamar a CLI.
    world.answer(decision.id, decision.options.last().unwrap());
    run(execute_ephemeral_turn(handle, message(&room, "@flint tente de novo"), None)).unwrap();
    assert_eq!(world.turns().len(), 1);
    world.accept_switch();
    world.wait_for_reply(&room);

    let state = world.app.state::<AppState>();
    let overrides: Vec<_> = state.temporary_overrides.lock().unwrap().values().cloned().collect();
    assert_eq!(overrides.len(), 1, "o desvio fica visível como temporário");
    assert_eq!((overrides[0].original_model.as_str(), overrides[0].model.as_str()), (LIMITED_MODEL, BACKUP_MODEL));
    let waited = Instant::now();
    loop {
        let messages = db(&world.app).list_ephemeral_messages(&room.id, 100).unwrap();
        let usage = messages.iter().filter(|m| m.text == ANSWER).find_map(|m| m.usage.clone());
        if let Some(usage) = usage {
            assert_eq!(serde_json::from_str::<Value>(&usage).unwrap()["isFallback"], true, "{usage}");
            break;
        }
        assert!(waited.elapsed() < STOP_DEADLINE, "{messages:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn equipe_sem_reserva_pergunta_antes_de_continuar_no_provedor_principal() {
    let world = world();
    world.agent_without_backup("flint", LIMITED_MODEL);
    world.main_provider_model(BACKUP_MODEL);
    let state = world.app.state::<AppState>();
    let flint = Agent::from_stored("flint").unwrap();
    let context = RequestContext::new(None, None, None);

    let _ = run(handle_request(world.app.handle(), &state, "revise o texto", flint.clone(), world.project, context));

    assert_eq!(world.turns().len(), 1, "nada roda no outro provedor sem a resposta");
    let decision = world.pending_decision().expect("pergunta se continua em outro provedor");
    assert_eq!((decision.agent, decision.room_id), (flint, None));
    world.accept_switch();
    world.wait_for_call_with(BACKUP_MODEL);
    assert!(world.calls().last().unwrap().contains(&format!("--model {BACKUP_MODEL}")));
    assert!(world.pending_decision().is_none());
}

#[test]
fn ramo_delegado_executa_sub_delegacao_e_retoma_chamador() {
    let world = world();
    world.agent("argo", BACKUP_MODEL, DELEGATES_LUMEN);
    world.agent("lumen", BACKUP_MODEL, "");
    let room = world.room(&["ember", "argo", "lumen"]);
    let mut turn = RoomTurn::open(
        world.app.handle(),
        db(&world.app),
        &message(&room, "Isole os anexos por thread"),
    )
    .unwrap();

    let work = vec![("argo".to_string(), "Investigue e corrija o bug de anexos".to_string())];
    let replies = run(turn.run_parallel_delegations(work)).unwrap();

    assert_eq!(replies, vec![("argo".to_string(), SUB_DONE.to_string())]);
    let messages = db(&world.app).list_ephemeral_messages(&room.id, 100).unwrap();
    assert!(
        messages.iter().any(|m| m.from_agent == "argo" && m.to_agent == "lumen"),
        "Argo deve delegar ao Lumen dentro do ramo: {messages:?}"
    );
    assert!(
        messages.iter().any(|m| m.from_agent == "lumen" && m.to_agent == "user" && m.text == ANSWER),
        "Lumen deve executar e responder na thread: {messages:?}"
    );
    assert!(
        messages.iter().any(|m| m.from_agent == "argo" && m.to_agent == "user" && m.text == SUB_DONE),
        "Argo deve ser retomado com a resposta do Lumen antes de devolver ao Ember: {messages:?}"
    );
}
