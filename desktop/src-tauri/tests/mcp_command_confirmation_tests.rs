use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use crate::db::NewProject;
use crate::orchestrator::command_consent::{COMMAND_CONFIRM_ALLOW, COMMAND_CONFIRM_DENY};
use crate::permissions::ExecutionMode;
use crate::session_key::SessionKey;
use crate::state::AppState;

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);
static PROJECT_CREATION: Mutex<()> = Mutex::new(());

// O app cria um projeto por vez em todo o processo: dois testes em paralelo recusariam a criação um do outro.
fn exclusive_creation() -> MutexGuard<'static, ()> {
    PROJECT_CREATION.lock().unwrap_or_else(PoisonError::into_inner)
}

const AGENT_REPLY: &str = "Continuei depois da confirmação";
const NEW_PROJECT: &str = "Projeto confirmado";
const AWAITING: &str = "awaiting_user_confirmation";

// Falhas que o teste cobre: aprovar executa o comando mas o agente nunca é acordado (turno morto);
// recusa sem aviso ao agente; o agente acordado sem saber o desfecho; modo Auto pulando o cartão.

pub(super) struct Sandbox {
    dir: PathBuf,
    program: PathBuf,
    log: PathBuf,
}

impl Sandbox {
    // CLI falsa que anota cada mensagem recebida (argumento -p ou linha NDJSON no stdin) e responde com sucesso.
    pub(super) fn new() -> Sandbox {
        Sandbox::replying(AGENT_REPLY)
    }

    pub(super) fn replying(reply: &str) -> Sandbox {
        let dir = crate::test_dirs::temp_dir().join(format!(
            "vokia-command-confirmation-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(dir.join("projeto")).expect("pasta do projeto");
        let log = dir.join("recebido.log");
        let line = json!({ "type": "result", "subtype": "success", "result": reply, "is_error": false });
        let source = dir.join("fake_cli.rs");
        std::fs::write(
            &source,
            format!(
                r#"use std::io::{{BufRead, Write}};
fn record(text: &str) {{
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open({log:?}).unwrap();
    writeln!(log, "{{text}}").unwrap();
}}
fn main() {{
    record(&std::env::args().skip(1).collect::<Vec<_>>().join(" "));
    let mut answered = false;
    for line in std::io::stdin().lock().lines() {{
        let Ok(line) = line else {{ break }};
        if line.trim().is_empty() {{ continue; }}
        record(&line);
        println!("{{}}", {result:?});
        std::io::stdout().flush().unwrap();
        answered = true;
    }}
    if !answered {{ println!("{{}}", {result:?}); }}
}}
"#,
                log = log.to_string_lossy(),
                result = line.to_string(),
            ),
        )
        .expect("fonte da CLI falsa");
        let program = dir.join(format!("claude{}", std::env::consts::EXE_SUFFIX));
        let status = std::process::Command::new("rustc")
            .arg(&source)
            .arg("-o")
            .arg(&program)
            .status()
            .expect("rustc deveria estar disponível nos testes");
        assert!(status.success(), "falha ao compilar a CLI falsa");
        Sandbox { dir, program, log }
    }

    pub(super) fn received(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    fn folder(&self, name: &str) -> PathBuf {
        let path = self.dir.join(name);
        std::fs::create_dir_all(&path).expect("pasta");
        path
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(super) fn setup(world: &World, sandbox: &Sandbox) -> (i64, Caller) {
    let path = sandbox.dir.join("projeto");
    let project = world
        .db()
        .insert_project(&NewProject {
            name: "Base",
            symbol: "folder",
            description: "",
            path: &path.to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto")
        .id;
    world
        .app
        .manage(crate::mcp::McpState::start(world.app.handle().clone()));
    super::support::use_fake_claude(&world.app, &sandbox.program);
    let state = world.app.state::<AppState>();
    state
        .permissions
        .set_mode(world.app.handle(), crate::permissions::ExecutionOrigin::project(project), ExecutionMode::Auto)
        .expect("modo auto");
    let ember = crate::agents::Agent::ember();
    (project, world.agent(ember.as_str(), "Ember", project))
}

fn create_project_args(folder: &Path) -> Value {
    json!({
        "input": {
            "name": NEW_PROJECT,
            "symbol": "folder",
            "description": "",
            "origin": { "kind": "folder", "path": folder.to_string_lossy() }
        }
    })
}

fn request_confirmation(world: &World, who: &Caller, name: &str, arguments: Value) -> u64 {
    let outcome = world.command(who, name, arguments);
    assert!(!outcome.is_error, "{}", outcome.text);
    let reply: Value = serde_json::from_str(&outcome.text).expect("JSON");
    assert_eq!(reply["status"], AWAITING, "modo Auto deve abrir o cartão: {reply}");
    assert!(
        reply["message"].as_str().unwrap_or_default().contains("nova mensagem")
            || reply["message"].as_str().unwrap_or_default().contains("new message"),
        "o agente precisa saber que o resultado chega depois: {reply}"
    );
    reply["decisionId"].as_u64().expect("decisionId")
}

fn answer(world: &World, id: u64, answer: &str) {
    let app = world.app.handle().clone();
    let answer = answer.to_string();
    tauri::async_runtime::block_on(async move {
        let state = app.state::<AppState>();
        crate::orchestrator::answer_decision(&app, &state, id, &answer).await
    })
    .expect("responder a decisão");
}

fn project_named(world: &World, name: &str) -> bool {
    world
        .db()
        .list_projects()
        .expect("projetos")
        .iter()
        .any(|project| project.name == name)
}

#[test]
fn aprovar_executa_o_comando_e_o_agente_continua_com_o_resultado() {
    let _creation = exclusive_creation();
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);
    let folder = sandbox.folder("novo");

    let id = request_confirmation(&world, &ember, "create_project", create_project_args(&folder));
    assert!(!project_named(&world, NEW_PROJECT), "nada roda antes da confirmação");

    answer(&world, id, COMMAND_CONFIRM_ALLOW);

    assert!(project_named(&world, NEW_PROJECT), "a aprovação executa o comando: {}", sandbox.received());
    let received = sandbox.received();
    assert!(
        received.contains("create_project") && received.contains(NEW_PROJECT),
        "o agente deve ser acordado com o resultado do comando: {received}"
    );
}

// Falhas cobertas: um turno por cartão respondido; desfecho perdido quando o outro cartão é ignorado ou fica sem
// resposta.
fn two_confirmations(world: &World, sandbox: &Sandbox, who: &Caller) -> (u64, u64) {
    let first = request_confirmation(world, who, "create_project", create_project_args(&sandbox.folder("um")));
    let second = request_confirmation(world, who, "create_project", create_project_args(&sandbox.folder("dois")));
    (first, second)
}

fn wait_for_resume(sandbox: &Sandbox) -> String {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !sandbox.received().contains("create_project") {
        assert!(std::time::Instant::now() < deadline, "o agente nunca foi retomado");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    sandbox.received()
}

#[test]
fn cartoes_do_mesmo_agente_respondidos_juntos_retomam_num_turno_so() {
    let _creation = exclusive_creation();
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);
    let (first, second) = two_confirmations(&world, &sandbox, &ember);

    answer(&world, first, COMMAND_CONFIRM_ALLOW);
    assert!(project_named(&world, NEW_PROJECT), "a aprovação executa na hora, sem esperar o outro cartão");
    assert_eq!(sandbox.received(), "", "o agente espera o outro cartão");

    answer(&world, second, COMMAND_CONFIRM_DENY);
    let received = sandbox.received();
    let resumes: Vec<&str> = received.lines().filter(|line| line.contains("create_project")).collect();
    assert_eq!(resumes.len(), 1, "um turno só: {received}");
    assert!(resumes[0].contains(NEW_PROJECT), "leva o resultado do aprovado: {received}");
    assert!(
        resumes[0].contains("recusou") || resumes[0].contains("declined"),
        "e a recusa do outro: {received}"
    );
}

#[test]
fn ignorar_o_ultimo_cartao_libera_o_desfecho_que_esperava() {
    let _creation = exclusive_creation();
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);
    let (first, second) = two_confirmations(&world, &sandbox, &ember);

    answer(&world, first, COMMAND_CONFIRM_ALLOW);
    crate::orchestrator::dismiss_decision(world.app.handle(), &world.app.state::<AppState>(), second).expect("ignorar");

    assert!(wait_for_resume(&sandbox).contains(NEW_PROJECT));
}

#[test]
fn cartao_sem_resposta_nao_prende_o_desfecho_do_outro() {
    let _creation = exclusive_creation();
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);
    let (first, _) = two_confirmations(&world, &sandbox, &ember);

    answer(&world, first, COMMAND_CONFIRM_ALLOW);
    assert_eq!(sandbox.received(), "");

    assert!(wait_for_resume(&sandbox).contains(NEW_PROJECT));
}

#[test]
fn recusar_nao_executa_e_o_agente_continua_sabendo_da_recusa() {
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);
    let folder = sandbox.folder("recusado");

    let id = request_confirmation(&world, &ember, "create_project", create_project_args(&folder));
    answer(&world, id, COMMAND_CONFIRM_DENY);

    assert!(!project_named(&world, NEW_PROJECT), "a recusa não executa o comando");
    let received = sandbox.received();
    assert!(
        received.contains("create_project") && (received.contains("recusou") || received.contains("declined")),
        "o agente deve ser acordado com a recusa: {received}"
    );
}

// Falha coberta: com o Ember ainda no turno que pediu a confirmação, a recusa ia para uma réplica sem o histórico e o
// Ember seguia achando que o cartão estava aberto.
#[test]
fn recusa_com_o_agente_ocupado_espera_na_fila_de_quem_pediu() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    let key = SessionKey { project_id: project, agent: crate::agents::Agent::ember() };
    let id = request_confirmation(&world, &ember, "create_project", create_project_args(&sandbox.folder("ocupado")));
    let state = world.app.state::<AppState>();
    state.flow.lock().unwrap().pending.insert(key.clone(), Default::default());

    answer(&world, id, COMMAND_CONFIRM_DENY);

    let flow = state.flow.lock().unwrap();
    let queued: Vec<&str> = flow.pending[&key].iter().map(|job| job.text.as_str()).collect();
    assert!(queued.len() == 1 && queued[0].contains("create_project"), "{queued:?}");
    assert_eq!(sandbox.received(), "", "nenhuma outra instância é acordada");
}

#[test]
fn comando_que_apaga_o_proprio_projeto_conclui_sem_tentar_retomar() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);

    let id = request_confirmation(&world, &ember, "delete_project", json!({ "id": project }));
    answer(&world, id, COMMAND_CONFIRM_ALLOW);

    assert!(
        !world.db().list_projects().unwrap().iter().any(|p| p.id == project),
        "o projeto foi apagado"
    );
    assert!(
        !sandbox.received().contains("delete_project"),
        "sem projeto não há turno a retomar"
    );
}

fn answered_decisions(world: &World, who: &Caller, arguments: Value) -> Vec<Value> {
    let outcome = world.command(who, "list_answered_decisions", arguments);
    assert!(!outcome.is_error, "{}", outcome.text);
    serde_json::from_str(&outcome.text).expect("JSON")
}

#[test]
fn consentimento_respondido_fica_no_historico_e_o_pendente_nao() {
    let _creation = exclusive_creation();
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    let approved = request_confirmation(&world, &ember, "create_project", create_project_args(&sandbox.folder("a")));

    assert!(
        answered_decisions(&world, &ember, json!({})).is_empty(),
        "consentimento ainda aberto não é histórico"
    );

    answer(&world, approved, COMMAND_CONFIRM_ALLOW);
    let denied = request_confirmation(&world, &ember, "create_project", create_project_args(&sandbox.folder("b")));
    answer(&world, denied, COMMAND_CONFIRM_DENY);
    request_confirmation(&world, &ember, "delete_project", json!({ "id": project }));

    let history = answered_decisions(&world, &ember, json!({ "projectId": project }));
    let answers: Vec<(u64, &str)> = history
        .iter()
        .map(|entry| (entry["id"].as_u64().unwrap(), entry["answer"].as_str().unwrap()))
        .collect();
    assert_eq!(
        answers,
        vec![(approved, COMMAND_CONFIRM_ALLOW), (denied, COMMAND_CONFIRM_DENY)],
        "só os respondidos, em ordem, com a resposta gravada"
    );
    assert_eq!(history[0]["kind"], "consentimento");
}

#[test]
fn delete_backlog_item_com_cascade_apaga_plano_e_etapas_apos_aprovacao() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    let card = world
        .db()
        .create_card(
            project,
            &crate::db::NewCard {
                title: "Card em cascata".to_string(),
                description: None,
                origin: "usuario".to_string(),
                links: Vec::new(),
            },
        )
        .unwrap();
    let plan: crate::db::ItemPlanInput =
        serde_json::from_value(json!({ "state": "proposto", "proposal": "Resumo\n#lote 1|Base|Meta\n- Tarefa" })).unwrap();
    world.db().save_item_plan(project, &card.id, &plan).unwrap();

    let arguments = json!({ "projectId": project, "itemId": card.id, "cascade": true });
    let id = request_confirmation(&world, &ember, "delete_backlog_item", arguments);
    answer(&world, id, COMMAND_CONFIRM_ALLOW);

    assert!(world.db().list_backlog(project).unwrap().items.is_empty());
    assert!(world.db().list_artifacts(project).unwrap().is_empty());
}

#[test]
fn agente_fixa_um_terminal_aberto_so_depois_da_aprovacao() {
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);
    let handle = world.app.handle();
    let request = serde_json::from_value(json!({ "providerId": "shell" })).expect("pedido de terminal");
    let terminal = crate::commands::pty::pty_spawn_exec(handle, request).expect("terminal");
    let kept = || world.app.state::<AppState>().pty.list_raw(false)[0].keep_awake;

    let id = request_confirmation(&world, &ember, "pty_set_keep_awake", json!({ "id": terminal.id, "keepAwake": true }));
    assert!(!kept(), "nada muda antes da confirmação");
    answer(&world, id, COMMAND_CONFIRM_ALLOW);

    assert!(kept());
    assert_eq!(world.db().terminals_kept_awake().unwrap(), vec![terminal.id.clone()]);
    world.app.state::<AppState>().pty.kill(handle, &terminal.id).expect("fechar");
    assert!(world.db().terminals_kept_awake().unwrap().is_empty(), "terminal fechado não deixa rastro");
}

#[test]
fn agente_reordena_terminais_so_depois_da_aprovacao() {
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);
    let handle = world.app.handle();
    let req = || serde_json::from_value(json!({ "providerId": "shell" })).expect("pedido de terminal");
    let first = crate::commands::pty::pty_spawn_exec(handle, req()).expect("primeiro terminal");
    let second = crate::commands::pty::pty_spawn_exec(handle, req()).expect("segundo terminal");
    let current_ids = || {
        world
            .app
            .state::<AppState>()
            .pty
            .list_raw(false)
            .into_iter()
            .map(|s| s.id)
            .collect::<Vec<_>>()
    };

    assert_eq!(current_ids(), vec![first.id.clone(), second.id.clone()]);
    let id = request_confirmation(
        &world,
        &ember,
        "pty_reorder_sessions",
        json!({ "orderedIds": [second.id.clone(), first.id.clone()] }),
    );
    assert_eq!(current_ids(), vec![first.id.clone(), second.id.clone()], "nada muda antes da confirmação");
    answer(&world, id, COMMAND_CONFIRM_ALLOW);

    assert_eq!(current_ids(), vec![second.id.clone(), first.id.clone()]);
    let persisted: Vec<String> = world
        .db()
        .load_pty_workspace()
        .unwrap()
        .sessions
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(persisted, vec![second.id.clone(), first.id.clone()]);
    world.app.state::<AppState>().pty.kill(handle, &first.id).expect("fechar primeiro");
    world.app.state::<AppState>().pty.kill(handle, &second.id).expect("fechar segundo");
}
