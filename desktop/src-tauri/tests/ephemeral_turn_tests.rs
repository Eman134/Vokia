// Falhas cobertas: thread parando no primeiro limite em vez de passar ao provedor reserva; ramo paralelo que falha sumindo
// da conversa; parada que deixa rodar os ramos na fila; modo da thread valendo fora dela; thread rodando com mais
// permissão que o projeto.
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::json;
use tauri::Manager;

use super::room_turn::{RoomMessage, RoomTurn};
use super::turn::execute_ephemeral_turn;
use crate::db::{Db, DbState, EphemeralMember, EphemeralRoom, ImportStrategy, NewEphemeralRoom, NewProject};
use crate::mcp::support::{build_app, run, use_fake_claude, FakeCli};
use crate::orchestrator::ephemeral_runtime::stop_ephemeral_turn;
use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::state::AppState;

const LIMITED_MODEL: &str = "haiku";
const BACKUP_MODEL: &str = "opus";
const SLOW: &str = "MARCA_LENTO";
const BROKEN: &str = "MARCA_QUEBRADO";
const ANSWER: &str = "Resposta da CLI";
const BRANCHES: usize = 10;
const SLOTS: usize = 8;
const STOP_DEADLINE: Duration = Duration::from_secs(40);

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
    let ok = json!({ "type": "result", "subtype": "success", "result": ANSWER, "is_error": false }).to_string();
    let limit = json!({ "type": "result", "is_error": true, "api_error_status": 429, "result": "You've hit your limit" }).to_string();
    format!(
        r#"use std::io::Write;
fn main() {{
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let all = args.join(" ").replace('\n', " ").replace('\r', " ");
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open({log:?}).unwrap();
    writeln!(log, "{{all}}").unwrap();
    if all.contains({SLOW:?}) {{ std::thread::sleep(std::time::Duration::from_secs(120)); }}
    if all.contains({BROKEN:?}) {{ eprintln!("quebrou"); std::process::exit(3); }}
    let model = args.iter().position(|a| a == "--model").and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    if model == {LIMITED_MODEL:?} {{ println!("{{}}", {limit:?}); std::process::exit(1); }}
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
    fn agent(&self, slug: &str, model: &str, instructions: &str) {
        let fallback = json!([{ "cli": "claude", "model": BACKUP_MODEL }]);
        let bundle = json!({ "schema": "vokia/agent@1", "payload": {
            "slug": slug, "name": slug, "cli": "claude", "model": model, "followDefaultLlm": false,
            "backupMode": "custom", "fallback": fallback, "extraInstructions": instructions,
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
fn thread_nao_ultrapassa_a_permissao_do_projeto() {
    let world = world();
    world.agent("lumen", BACKUP_MODEL, "");
    db(&world.app).set_permission_level(world.project, crate::permissions::PermissionLevel::Leitura).unwrap();
    let room = world.room(&["lumen"]);
    let send = |mode| {
        let result = run(execute_ephemeral_turn(world.app.handle(), message(&room, "@lumen ajuste"), Some(mode))).unwrap();
        assert_eq!(result.error, None, "{mode:?}");
    };

    send(ExecutionMode::Planning);
    send(ExecutionMode::Bypass);

    let access = |call: &str| {
        let args: Vec<&str> = call.split(' ').collect();
        let value = |flag| args.iter().position(|arg| *arg == flag).map(|at| args[at + 1].to_string());
        (value("--permission-mode"), value("--disallowedTools"), value("--tools"))
    };
    let calls = world.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(access(&calls[0]), access(&calls[1]), "bypass na thread não libera o que o projeto só deixa ler");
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
