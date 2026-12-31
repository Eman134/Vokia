use super::*;
use tauri::Manager;

use super::super::prompts::channel_note;
use crate::agents::Agent;
use crate::db::DbState;
use crate::events::Speaker;
use crate::orchestrator::{FlowError, RequestOutcome};
use crate::session_key::SessionKey;
use crate::state::{AppState, FlowQueue, QueuedJob, RequestContext, WaitingReason};

pub(super) fn next_job(state: &AppState, key: SessionKey) -> Result<Option<QueuedJob>, FlowError> {
    Ok(drain_next_jobs_with_db(None, state, key)?.into_iter().next())
}

#[test]
fn tok1_interpreter_fast_path_cobre_marcadores_e_variaveis_ativas() {
    use crate::task::needs_llm_interpreter;

    for request in ["Oi", "Crie um card de login", "@Lumen ajuste o botão"] {
        assert!(!needs_llm_interpreter(request, false), "pedido sem marcador: {request}");
    }
    for request in [
        "contem até 20 alternadamente",
        "atualize $contador",
        "pronto quando o relatório existir",
    ] {
        assert!(needs_llm_interpreter(request, false), "pedido com marcador: {request}");
    }
    assert!(needs_llm_interpreter("continue", true));
}

#[test]
fn tok1_fast_definition_trunca_utf8_e_inclui_agente_mencionado_uma_vez() {
    use crate::agents::{Agent, AgentRegistry};
    use crate::task::fast_definition;

    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-fast-definition-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let team = AgentRegistry::load(&dir).team().expect("time padrão");
    let origin = Agent::ember();
    let request = format!("@Lumen {}", "á".repeat(400));

    let definition = fast_definition(&origin, &request, &team, true);

    assert!(definition.nova_tarefa);
    assert_eq!(definition.objetivo, definition.criterion);
    assert_eq!(definition.objetivo.chars().count(), 300);
    assert_eq!(definition.participants.first(), Some(&origin));
    assert_eq!(definition.participants.get(1), Some(&team.named("Lumen").unwrap()));
    assert_eq!(definition.participants.len(), 2);
    assert!(!definition.verify);
    assert!(!definition.alternate);
    assert!(definition.variables.is_empty());
    assert!(definition.stop.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pedido_sem_canal_chega_ao_agente_identico_byte_a_byte() {
    assert_eq!(
        with_channel_note("faça isso\ne aquilo", None),
        "faça isso\ne aquilo"
    );
}

#[test]
fn nota_do_canal_entra_uma_vez_no_fim_do_pedido() {
    let found = FoundChannel {
        id: 1,
        note: channel_note(
            "front",
            &["Lumen".to_string(), "Flint".to_string()],
            &[],
            crate::i18n::Locale::EnUs,
        ),
    };

    let request = with_channel_note("faça isso", Some(&found));

    assert!(request.starts_with("faça isso\nMessage sent in channel #front (members: Lumen, Flint)."));
    assert!(request.contains("#convidar-canal"));

    let note_pt = channel_note(
        "front",
        &["Lumen".to_string(), "Flint".to_string()],
        &[],
        crate::i18n::Locale::PtBr,
    );
    assert!(note_pt.starts_with("Mensagem enviada no canal #front (membros: Lumen, Flint)."));
    assert!(note_pt.contains("#convidar-canal"));
}

mod dispatch {
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::agents::replica_id;
    use crate::mcp::support::build_app;

    static NEXT_DIR: AtomicU32 = AtomicU32::new(0);
    const PROJECT: i64 = 1;
    const REQUEST: &str = "implemente o login";

    struct Setup {
        app: tauri::App,
        dir: std::path::PathBuf,
    }

    impl Drop for Setup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn setup() -> Setup {
        let dir = crate::test_dirs::temp_dir().join(format!(
            "vokia-flow-dispatch-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).expect("diretório temporário");
        Setup {
            app: build_app(&dir),
            dir,
        }
    }

    fn agent(id: &str) -> Agent {
        Agent::from_stored(id).expect("agente")
    }

    fn key(agent: Agent) -> SessionKey {
        SessionKey {
            project_id: PROJECT,
            agent,
        }
    }

    fn mark_running(setup: &Setup, agents: &[Agent]) {
        let state = setup.app.state::<AppState>();
        let mut flow = state.flow.lock().unwrap();
        for agent in agents {
            flow.pending.insert(key(agent.clone()), VecDeque::new());
        }
    }

    fn dispatch(setup: &Setup, max_instances: i64, max_parallel: i64) {
        let state = setup.app.state::<AppState>();
        dispatch_request(
            setup.app.handle(),
            &state,
            PROJECT,
            &agent("lumen"),
            REQUEST,
            RequestContext::new(None, None, None),
            max_instances,
            max_parallel,
        )
        .expect("o despacho deveria aceitar o pedido");
    }

    fn waiting_texts(setup: &Setup) -> Vec<String> {
        let state = setup.app.state::<AppState>();
        let flow = state.flow.lock().unwrap();
        flow.waiting
            .get(&PROJECT)
            .map(|queue| queue.iter().map(|job| job.text.clone()).collect())
            .unwrap_or_default()
    }

    fn queued_on(setup: &Setup, agent: Agent) -> usize {
        let state = setup.app.state::<AppState>();
        let flow = state.flow.lock().unwrap();
        flow.pending.get(&key(agent)).map_or(0, VecDeque::len)
    }

    fn running_count(setup: &Setup) -> usize {
        let state = setup.app.state::<AppState>();
        let flow = state.flow.lock().unwrap();
        flow.pending.len()
    }

    #[test]
    fn no_teto_de_max_parallel_a_delegacao_espera_no_projeto_e_nao_inicia_fluxo() {
        let setup = setup();
        mark_running(&setup, &[agent("argo")]);

        dispatch(&setup, 2, 1);

        assert_eq!(waiting_texts(&setup), vec![REQUEST.to_string()]);
        assert_eq!(running_count(&setup), 1);
    }

    #[test]
    fn instancia_livre_da_replica_tambem_espera_quando_o_teto_ja_esta_cheio() {
        let setup = setup();
        mark_running(&setup, &[agent("lumen"), agent("argo")]);

        dispatch(&setup, 2, 2);

        assert_eq!(waiting_texts(&setup), vec![REQUEST.to_string()]);
        assert_eq!(running_count(&setup), 2);
    }

    #[test]
    fn todas_as_instancias_ocupadas_enfileiram_na_base_sem_esperar_o_teto() {
        let setup = setup();
        mark_running(&setup, &[agent("lumen"), replica_id(&agent("lumen"), 2)]);

        dispatch(&setup, 2, 8);

        assert_eq!(queued_on(&setup, agent("lumen")), 1);
        assert!(waiting_texts(&setup).is_empty());
        assert_eq!(running_count(&setup), 2);
    }

    #[test]
    fn flow_error_is_cli_failure_verdadeiro_apenas_para_claude_error() {
        let cli_exit = FlowError::Claude(
            crate::claude::ClaudeError::Exit {
                code: Some(2),
                message: "Error: -p took --input-format as its prompt".to_string(),
            }
            .with_cli("antigravity"),
        );
        assert!(cli_exit.is_cli_failure());
        assert!(!cli_exit.is_limit());

        let cli_reported = FlowError::Claude(
            crate::claude::ClaudeError::Reported("falha de rede".to_string()).with_cli("antigravity"),
        );
        assert!(cli_reported.is_cli_failure());

        assert!(!FlowError::CliUnavailable("sem cli".to_string()).is_cli_failure());
        assert!(!FlowError::UnknownDecision.is_cli_failure());
        assert!(!FlowError::QueuePoisoned.is_cli_failure());
    }

    #[test]
    fn emit_error_message_persiste_erro_de_cli_no_historico_com_is_error_true() {
        let setup = setup();
        let db_state = setup.app.state::<crate::db::DbState>();
        let db = db_state.db().expect("banco aberto");
        let project_id = db
            .insert_project(&crate::db::NewProject {
                name: "proj-ui-err",
                symbol: "folder",
                description: "",
                path: "C:/projetos/proj-ui-err",
                origin_kind: "folder",
                origin_repo: None,
            })
            .expect("projeto")
            .id;

        let err = FlowError::Claude(
            crate::claude::ClaudeError::Exit {
                code: Some(2),
                message: "Error: -p took --input-format as its prompt".to_string(),
            }
            .with_cli("antigravity"),
        );
        assert!(err.is_cli_failure());

        crate::orchestrator::emit::emit_error_message(
            setup.app.handle(),
            project_id,
            Speaker::from(agent("lumen")),
            crate::orchestrator::emit::MessageScope {
                channel_id: Some(9),
                item_id: None,
            },
            &err.to_string(),
        )
        .expect("deve emitir e gravar mensagem de erro");

        let history = db.load_history(project_id).expect("historico");
        assert_eq!(history.len(), 1);
        match &history[0] {
            crate::events::VokiaEvent::Message {
                from,
                to,
                text,
                channel_id,
                is_error,
                ..
            } => {
                assert_eq!(*from, Speaker::from(agent("lumen")));
                assert_eq!(*to, Speaker::User);
                assert_eq!(
                    text,
                    "A CLI antigravity saiu com código 2: Error: -p took --input-format as its prompt"
                );
                assert_eq!(*channel_id, Some(9));
                assert!(*is_error, "erro de CLI deve carregar com is_error = true");
            }
            other => panic!("esperava VokiaEvent::Message, veio {other:?}"),
        }
    }

    fn history_project(setup: &Setup, name: &str) -> i64 {
        let db_state = setup.app.state::<crate::db::DbState>();
        let db = db_state.db().expect("banco aberto");
        let project_id = db
            .insert_project(&crate::db::NewProject {
                name,
                symbol: "folder",
                description: "",
                path: &format!("C:/projetos/{name}"),
                origin_kind: "folder",
                origin_repo: None,
            })
            .expect("projeto")
            .id;
        project_id
    }

    fn history_of(setup: &Setup, project_id: i64) -> Vec<crate::events::VokiaEvent> {
        let db_state = setup.app.state::<crate::db::DbState>();
        let db = db_state.db().expect("banco aberto");
        db.load_history(project_id).expect("historico")
    }

    #[test]
    fn pedido_sem_canal_nem_card_roda_no_geral() {
        use crate::state::RequestContext;
        let channel = |item: Option<&str>, channel_id| RequestContext::new(None, item.map(str::to_string), channel_id).channel_id;

        assert_eq!(channel(None, None), Some(0));
        assert_eq!(channel(Some("  "), None), Some(0), "card em branco é o mesmo que nenhum");
        assert_eq!(channel(Some("PP-1"), None), None);
        assert_eq!(channel(None, Some(4)), Some(4));
    }

    #[test]
    fn mensagem_entre_agentes_de_um_fluxo_de_canal_leva_canal_e_task() {
        use crate::orchestrator::emit::{emit_message, MessageScope};
        let setup = setup();
        let project_id = history_project(&setup, "proj-escopo-agentes");

        emit_message(
            setup.app.handle(),
            project_id,
            Speaker::from(agent("ember")),
            Speaker::from(agent("lumen")),
            "faça a tela",
            MessageScope {
                channel_id: Some(4),
                item_id: Some("PP-1"),
            },
            None,
            None,
            None,
        )
        .expect("deve emitir e gravar");

        let history = history_of(&setup, project_id);
        match history.as_slice() {
            [crate::events::VokiaEvent::Message { from, to, channel_id, item_id, .. }] => {
                assert_eq!(*from, Speaker::from(agent("ember")));
                assert_eq!(*to, Speaker::from(agent("lumen")));
                assert_eq!(*channel_id, Some(4), "o canal do fluxo vale também entre agentes");
                assert_eq!(item_id.as_deref(), Some("PP-1"));
            }
            other => panic!("esperava uma mensagem, veio {other:?}"),
        }
    }

    #[test]
    fn mensagem_de_fluxo_sem_canal_nem_task_vai_para_o_geral() {
        use crate::orchestrator::emit::{emit_message, MessageScope};
        let setup = setup();
        let project_id = history_project(&setup, "proj-escopo-vazio");

        emit_message(
            setup.app.handle(),
            project_id,
            Speaker::from(agent("ember")),
            Speaker::from(agent("lumen")),
            "conversa solta",
            MessageScope::default(),
            None,
            None,
            None,
        )
        .expect("deve emitir e gravar");

        match history_of(&setup, project_id).as_slice() {
            [crate::events::VokiaEvent::Message { channel_id: Some(0), item_id: None, .. }] => {}
            other => panic!("esperava mensagem no #geral e sem task, veio {other:?}"),
        }
    }
}

mod waiting_reconcile {
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};

    use serde_json::Value;
    use tauri::{Listener, Manager};

    use super::*;
    use crate::events::{AgentState, DecisionKind, EVENT_NAME};
    use crate::mcp::support::build_app;
    use crate::orchestrator::emit::{emit_state, reconcile_waiting};
    use crate::state::{AppState, Batch, PendingDecision};

    static NEXT_DIR: AtomicU32 = AtomicU32::new(0);
    const PROJECT: i64 = 1;

    struct World {
        app: tauri::App,
        dir: std::path::PathBuf,
        events: Arc<Mutex<Vec<Value>>>,
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn world() -> World {
        let dir = crate::test_dirs::temp_dir().join(format!(
            "vokia-waiting-reconcile-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::SeqCst)
        ));
        let app = build_app(&dir);
        let events: Arc<Mutex<Vec<Value>>> = Arc::default();
        let sink = events.clone();
        app.handle().listen(EVENT_NAME, move |event| {
            if let Ok(value) = serde_json::from_str::<Value>(event.payload()) {
                sink.lock().unwrap().push(value);
            }
        });
        World { app, dir, events }
    }

    fn agent(id: &str) -> Agent {
        Agent::from_stored(id).expect("agente")
    }

    fn last_state_for(world: &World, target: &str) -> Option<String> {
        world
            .events
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|event| event["type"] == "agent-state" && event["agent"] == target)
            .and_then(|event| event["state"].as_str().map(str::to_string))
    }

    #[test]
    fn agente_em_waiting_sem_motivo_ativo_volta_para_idle() {
        let world = world();
        let state = world.app.state::<AppState>();
        let flint = agent("flint");

        emit_state(world.app.handle(), PROJECT, flint.clone(), AgentState::Waiting, None).unwrap();
        assert_eq!(last_state_for(&world, "flint").as_deref(), Some("waiting"));

        reconcile_waiting(world.app.handle(), &state, PROJECT);

        assert_eq!(last_state_for(&world, "flint").as_deref(), Some("idle"));
        assert!(!state
            .flow
            .lock()
            .unwrap()
            .agent_states
            .contains_key(&(PROJECT, flint)));
    }

    #[test]
    fn agentes_com_execucao_batch_decisao_ou_turn_waiter_permanecem_waiting_ate_encerrar() {
        let world = world();
        let state = world.app.state::<AppState>();
        let ember = agent("ember");
        let argo = agent("argo");
        let lumen = agent("lumen");
        let flint = agent("flint");

        for a in [&ember, &argo, &lumen, &flint] {
            emit_state(world.app.handle(), PROJECT, a.clone(), AgentState::Waiting, None).unwrap();
        }

        let ember_key = SessionKey {
            project_id: PROJECT,
            agent: ember.clone(),
        };
        {
            let mut flow = state.flow.lock().unwrap();
            flow.pending.insert(ember_key.clone(), VecDeque::new());
            flow.turn_waiters
                .insert(ember_key.clone(), vec![flint.clone()]);
            flow.batches.insert(
                1,
                Batch {
                    project_id: PROJECT,
                    leader: argo.clone(),
                    objective: "obj".to_string(),
                    variables: Vec::new(),
                    channel_id: None,
                    item_id: None,
                    pending: 1,
                    results: Vec::new(),
                    usages: Vec::new(),
                    activities: Vec::new(),
                    dispatched: Vec::new(),
                    started: Vec::new(),
                    returned: Vec::new(),
                    counters: Default::default(),
                    returns_to: None,
                },
            );
        }
        state.decisions.lock().unwrap().insert(
            99,
            PendingDecision {
                agent: lumen.clone(),
                project_id: PROJECT,
                kind: DecisionKind::Pergunta,
                title: "t".to_string(),
                request: "r".to_string(),
                item_id: None,
                options: Vec::new(),
                detail: String::new(),
                questions: Vec::new(),
                channel_id: None,
                room_id: None,
            },
        );

        reconcile_waiting(world.app.handle(), &state, PROJECT);
        for name in ["ember", "argo", "lumen", "flint"] {
            assert_eq!(
                last_state_for(&world, name).as_deref(),
                Some("waiting"),
                "{name} deveria continuar waiting"
            );
        }

        {
            let mut flow = state.flow.lock().unwrap();
            flow.pending.remove(&ember_key);
            flow.turn_waiters.remove(&ember_key);
            flow.batches.remove(&1);
        }
        state.decisions.lock().unwrap().remove(&99);

        reconcile_waiting(world.app.handle(), &state, PROJECT);
        for name in ["ember", "argo", "lumen", "flint"] {
            assert_eq!(
                last_state_for(&world, name).as_deref(),
                Some("idle"),
                "{name} deveria voltar para idle"
            );
        }
    }

    #[test]
    fn abandon_flow_reconcilia_agente_preso_em_waiting() {
        let world = world();
        let state = world.app.state::<AppState>();
        let lumen = agent("lumen");
        let key = SessionKey {
            project_id: PROJECT,
            agent: lumen.clone(),
        };
        state.flow.lock().unwrap().pending.insert(key.clone(), VecDeque::new());
        emit_state(world.app.handle(), PROJECT, lumen, AgentState::Waiting, None).unwrap();

        abandon_flow(world.app.handle(), &state, &key, None);

        assert_eq!(last_state_for(&world, "lumen").as_deref(), Some("idle"));
    }

    #[tokio::test]
    async fn concluir_validacao_final_tira_lider_de_waiting() {
        let world = world();
        let db_state = world.app.state::<DbState>();
        let db = db_state.db().expect("banco aberto");
        let project = db
            .insert_project(&crate::db::NewProject {
                name: "proj-validacao",
                symbol: "folder",
                description: "",
                path: &world.dir.to_string_lossy(),
                origin_kind: "folder",
                origin_repo: None,
            })
            .expect("projeto");
        let created = db
            .create_card(
                project.id,
                &crate::db::NewCard {
                    title: "Card teste".to_string(),
                    description: None,
                    origin: "usuario".to_string(),
                    links: Vec::new(),
                },
            )
            .expect("card");
        db.advance_card(project.id, &created.id, "In review")
            .expect("in review");

        let state = world.app.state::<AppState>();
        let argo = agent("argo");
        state.decisions.lock().unwrap().insert(
            7,
            PendingDecision {
                agent: argo.clone(),
                project_id: project.id,
                kind: DecisionKind::Validacao,
                title: "Validação final".to_string(),
                request: "Card teste".to_string(),
                item_id: Some(created.id),
                options: vec!["Concluir".to_string(), "Devolver".to_string()],
                detail: String::new(),
                questions: Vec::new(),
                channel_id: None,
                room_id: None,
            },
        );
        emit_state(world.app.handle(), project.id, argo, AgentState::Waiting, None).unwrap();

        answer_decision(world.app.handle(), &state, 7, "Concluir")
            .await
            .expect("concluir validacao");

        assert_eq!(last_state_for(&world, "argo").as_deref(), Some("idle"));
    }
}

mod parallel_improvements {
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use tauri::Manager;

    use super::*;
    use crate::agents::replica_id;
    use crate::events::AgentState;
    use crate::mcp::support::build_app;
    use crate::state::AppState;

    static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

    fn setup() -> (tauri::App, std::path::PathBuf) {
        let dir = crate::test_dirs::temp_dir().join(format!(
            "vokia-parallel-improvements-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        (build_app(&dir), dir)
    }

    fn agent(id: &str) -> Agent {
        Agent::from_stored(id).expect("agent")
    }

    #[tokio::test]
    async fn task_lock_por_thread_permite_replicas_e_cards_paralelos_no_mesmo_projeto() {
        let (app, dir) = setup();
        let state = app.state::<AppState>();

        let lock_a = state.sessions.task_lock(1, "agent:argo:PP-1");
        let lock_b = state.sessions.task_lock(1, "agent:argo-2:PP-2");
        let _guard_a = lock_a.lock_owned().await;
        let acquired_b = tokio::time::timeout(Duration::from_millis(100), lock_b.lock_owned()).await;
        assert!(acquired_b.is_ok(), "réplica/card distinto não pode esperar task_lock");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replica_ociosa_faz_work_stealing_da_fila_da_instancia_base() {
        let (app, dir) = setup();
        let state = app.state::<AppState>();
        let lumen = agent("lumen");
        let vexa_2 = replica_id(&lumen, 2);
        {
            let mut flow = state.flow.lock().unwrap();
            flow.pending.insert(SessionKey { project_id: 1, agent: lumen.clone() }, VecDeque::new());
            flow.pending.insert(SessionKey { project_id: 1, agent: vexa_2.clone() }, VecDeque::new());
        }
        dispatch_request(
            app.handle(),
            &state,
            1,
            &lumen,
            "pedido-roubavel",
            RequestContext::new(None, None, None),
            2,
            8,
        )
        .unwrap();

        let stolen = next_job(&state, SessionKey { project_id: 1, agent: vexa_2.clone() })
            .expect("next_job")
            .expect("lumen-2 deveria roubar o pedido da fila de lumen");
        assert_eq!(stolen.text, "pedido-roubavel");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn queue_on(state: &AppState, agent: &Agent, items: &[&str]) {
        let mut flow = state.flow.lock().unwrap();
        let queue = flow
            .pending
            .entry(SessionKey { project_id: 1, agent: agent.clone() })
            .or_default();
        for item in items {
            let context = RequestContext::new(None, Some((*item).to_string()), None);
            queue.push_back(crate::state::QueuedJob::new(None, format!("pedido-{item}"), context));
        }
    }

    fn run_card(state: &AppState, agent: &Agent, item: &str) {
        let mut flow = state.flow.lock().unwrap();
        flow.pending.entry(SessionKey { project_id: 1, agent: agent.clone() }).or_default();
        flow.running.insert(SessionKey { project_id: 1, agent: agent.clone() }, item.to_string());
    }

    #[test]
    fn canal_do_turno_e_guardado_por_card_e_nao_vaza_entre_cards_do_mesmo_agente() {
        let (app, dir) = setup();
        let state = app.state::<AppState>();
        let lumen = agent("lumen");
        crate::orchestrator::emit::set_agent_channel(app.handle(), 1, &lumen, Some("A"), Some(10));
        crate::orchestrator::emit::set_agent_channel(app.handle(), 1, &lumen, Some("B"), Some(20));
        let channel = |item: Option<&str>| crate::orchestrator::emit::agent_channel(app.handle(), 1, &lumen, item);

        assert_eq!(channel(Some("A")), Some(10));
        assert_eq!(channel(Some("B")), Some(20));
        assert_eq!(channel(Some("C")), None, "card sem turno não herda o canal de outro");
        assert_eq!(channel(None), None, "sem card e com dois cards em paralelo o canal é ambíguo");

        state.flow.lock().unwrap().forget_agent_channels(1, &lumen, Some("A"));
        assert_eq!(channel(Some("A")), None);
        assert_eq!(channel(Some("B")), Some(20), "terminar um card não apaga o canal do outro");
        assert_eq!(channel(None), Some(20), "com um só canal registrado o agente sem card o usa");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replica_nao_rouba_pedido_de_card_que_o_base_executa_mas_leva_o_de_outro_card() {
        let (app, dir) = setup();
        let state = app.state::<AppState>();
        let lumen = agent("lumen");
        let lumen_2 = replica_id(&lumen, 2);
        run_card(&state, &lumen, "A");
        queue_on(&state, &lumen, &["A", "B", "A"]);
        queue_on(&state, &lumen_2, &[]);

        let stolen = next_job(&state, SessionKey { project_id: 1, agent: lumen_2 })
            .expect("next_job")
            .expect("o pedido do card B deveria sair do fim da fila");
        assert_eq!(stolen.text, "pedido-B");
        let flow = state.flow.lock().unwrap();
        let left: Vec<_> = flow.pending[&SessionKey { project_id: 1, agent: lumen }].iter().map(|job| job.text.as_str()).collect();
        assert_eq!(left, ["pedido-A", "pedido-A"], "os pedidos do card A seguem em ordem com o dono");
        drop(flow);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replica_ociosa_nao_leva_nada_quando_so_ha_pedidos_do_card_do_dono() {
        let (app, dir) = setup();
        let state = app.state::<AppState>();
        let lumen = agent("lumen");
        let lumen_2 = replica_id(&lumen, 2);
        run_card(&state, &lumen, "A");
        queue_on(&state, &lumen, &["A", "A"]);
        queue_on(&state, &lumen_2, &[]);

        let none = next_job(&state, SessionKey { project_id: 1, agent: lumen_2.clone() }).expect("next_job");
        assert!(none.is_none());
        let flow = state.flow.lock().unwrap();
        assert!(!flow.pending.contains_key(&SessionKey { project_id: 1, agent: lumen_2 }), "réplica sem trabalho encerra a sessão");
        assert_eq!(flow.pending[&SessionKey { project_id: 1, agent: lumen }].len(), 2);
        drop(flow);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dono_do_card_continua_pegando_seus_pedidos_do_inicio_da_fila_do_base() {
        let (app, dir) = setup();
        let state = app.state::<AppState>();
        let lumen = agent("lumen");
        let lumen_2 = replica_id(&lumen, 2);
        run_card(&state, &lumen_2, "A");
        queue_on(&state, &lumen, &["A", "B"]);
        queue_on(&state, &lumen_2, &[]);

        let taken = next_job(&state, SessionKey { project_id: 1, agent: lumen_2 })
            .expect("next_job")
            .expect("o dono pega o próprio card");
        assert_eq!(taken.text, "pedido-A");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn agente_em_waiting_nao_consome_vaga_de_max_parallel() {
        let (app, dir) = setup();
        let state = app.state::<AppState>();
        let argo = agent("argo");
        let lumen = agent("lumen");
        {
            let mut flow = state.flow.lock().unwrap();
            flow.pending.insert(SessionKey { project_id: 1, agent: argo.clone() }, VecDeque::new());
            flow.pending.insert(SessionKey { project_id: 1, agent: lumen.clone() }, VecDeque::new());
            flow.agent_states.insert((1, argo), AgentState::Waiting);
        }

        dispatch_request(
            app.handle(),
            &state,
            1,
            &lumen,
            "segundo-worker",
            RequestContext::new(None, None, None),
            2,
            2,
        )
        .unwrap();

        let flow = state.flow.lock().unwrap();
        assert!(
            flow.waiting.get(&1).is_none_or(VecDeque::is_empty),
            "lumen-2 deveria iniciar sem ir para waiting quando argo está apenas Waiting"
        );
        assert!(flow.pending.contains_key(&SessionKey { project_id: 1, agent: replica_id(&lumen, 2) }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ember_usa_multiplas_instancias_quando_ocupado() {
        let (app, dir) = setup();
        let state = app.state::<AppState>();
        let ember = Agent::ember();
        assert_eq!(pick_ember_instance(&state, 1), ember);

        state
            .flow
            .lock()
            .unwrap()
            .pending
            .insert(SessionKey { project_id: 1, agent: ember.clone() }, VecDeque::new());
        assert_eq!(pick_ember_instance(&state, 1), replica_id(&ember, 2));

        state
            .flow
            .lock()
            .unwrap()
            .pending
            .insert(SessionKey { project_id: 1, agent: replica_id(&ember, 2) }, VecDeque::new());
        assert_eq!(pick_ember_instance(&state, 1), replica_id(&ember, 3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn queue_metrics_reporta_filas_e_esperas_com_motivo() {
        let (app, dir) = setup();
        let state = app.state::<AppState>();
        let lumen = agent("lumen");
        {
            let mut flow = state.flow.lock().unwrap();
            flow.pending.insert(SessionKey { project_id: 1, agent: lumen.clone() }, VecDeque::new());
        }
        dispatch_request(
            app.handle(),
            &state,
            1,
            &lumen,
            "espera-teto",
            RequestContext::new(None, Some("PP-9".to_string()), None),
            2,
            1,
        )
        .unwrap();

        let metrics = queue_metrics(&state).expect("queue_metrics");
        assert_eq!(metrics.active_instances, 1);
        assert_eq!(metrics.total_waiting, 1);
        assert_eq!(metrics.waiting_delegations[0].reason, WaitingReason::MaxParallel);
        assert_eq!(metrics.waiting_delegations[0].item_id.as_deref(), Some("PP-9"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn refinery_lock_e_isolado_por_projeto() {
        let (app, dir) = setup();
        let state = app.state::<AppState>();
        let r1 = state.sessions.refinery_lock(1);
        let r2 = state.sessions.refinery_lock(2);
        let _g1 = r1.lock_owned().await;
        let g2 = tokio::time::timeout(Duration::from_millis(100), r2.lock_owned()).await;
        assert!(g2.is_ok(), "refinery_lock de projetos diferentes não deve bloquear");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn worktree_context_e_persistencia_cobrem_sequencial_paralelo_e_limpeza() {
        let (app, dir) = setup();
        let db_state = app.state::<DbState>();
        let db = db_state.require().expect("db");
        let dir_str = dir.to_string_lossy().to_string();
        let project = db
            .insert_project(&crate::db::NewProject {
                name: "Proj",
                path: &dir_str,
                description: "",
                symbol: "folder",
                origin_kind: "folder",
                origin_repo: None,
            })
            .expect("projeto");
        let pid = project.id;

        let card1 = db
            .create_card(
                pid,
                &crate::db::NewCard {
                    title: "Card 1".to_string(),
                    description: None,
                    origin: "usuario".to_string(),
                    links: Vec::new(),
                },
            )
            .expect("card1");
        db.advance_card(pid, &card1.id, "In progress").unwrap();

        let flow = FlowQueue::default();
        let wt_root = dir.join("worktrees");

        // 1. Task sequencial isolada: sem worktree existente, sem outro card ativo, sem paralelismo
        let isolated =
            resolve_worktree_context(Some(&db), &flow, pid, &card1.id, &wt_root, false, None)
                .unwrap();
        assert_eq!(isolated.target_item_id, card1.id);
        assert!(!isolated.context.has_existing_worktree);
        assert!(!isolated.context.project_in_use);
        assert!(!isolated.context.parallel_intent);
        assert!(!crate::orchestration::worktree_policy::should_use(
            "paralelo",
            &isolated.context,
            Some(&isolated.target_item_id)
        ));

        // 2. Persistência de worktree_path/branch e count_team_worktrees
        db.set_item_worktree(pid, &card1.id, Some("/tmp/wt/card-1"), Some("feat/card-1"))
            .unwrap();
        let card = db.read_card(pid, &card1.id).unwrap();
        assert_eq!(card.worktree_path.as_deref(), Some("/tmp/wt/card-1"));
        assert_eq!(card.branch.as_deref(), Some("feat/card-1"));
        assert_eq!(db.count_team_worktrees(&card1.who).unwrap(), 1);
        assert_eq!(db.count_team_worktrees("outro-agente").unwrap(), 0);

        // Limpeza de worktree (como watchdog::done_cleanup em Removed/Absent)
        db.set_item_worktree(pid, &card1.id, None, None).unwrap();
        let cleared = db.read_card(pid, &card1.id).unwrap();
        assert!(cleared.worktree_path.is_none());
        assert!(cleared.branch.is_none());
        assert_eq!(db.count_team_worktrees(&card1.who).unwrap(), 0);

        // Card inexistente retorna erro
        assert!(db
            .set_item_worktree(pid, "inexistente", Some("/tmp/wt"), Some("b"))
            .is_err());

        // 3. Dois cards simultâneos no mesmo projeto -> project_in_use = true
        let card2 = db
            .create_card(
                pid,
                &crate::db::NewCard {
                    title: "Card 2".to_string(),
                    description: None,
                    origin: "usuario".to_string(),
                    links: Vec::new(),
                },
            )
            .expect("card2");
        db.advance_card(pid, &card2.id, "In progress").unwrap();
        let mut flow_busy = FlowQueue::default();
        flow_busy.open_branches.insert((pid, card2.id.clone()), 1);
        let concurrent = resolve_worktree_context(
            Some(&db),
            &flow_busy,
            pid,
            &card1.id,
            &wt_root,
            false,
            None,
        )
        .unwrap();
        assert!(concurrent.context.project_in_use);
        assert!(crate::orchestration::worktree_policy::should_use(
            "paralelo",
            &concurrent.context,
            Some(&concurrent.target_item_id)
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

mod orchestration_continuity {
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use serde_json::Value;
    use tauri::{Listener, Manager};

    use super::*;
    use crate::agents::{replica_id, AgentRegistry, Team};
    use crate::claude::{ToolActivity, ToolCategory, ToolStatus, TurnActivity, TurnUsage};
    use crate::db::{ItemPlanInput, NewCard, NewProject};
    use crate::events::{AgentState, DecisionKind, EVENT_NAME};
    use crate::mcp::support::build_app;
    use crate::orchestrator::turn_plan::{TurnPlan, TurnPlanStep, TurnPlanStepStatus};
    use crate::orchestrator::validation;
    use crate::events::Speaker;
    use crate::i18n::Locale;
    use crate::state::{
        ActiveDelegation, AppState, Batch, DeferredSettlement, DeferredWake, HeldRequest, PendingDecision,
        QueuedJob, RequestContext, WaitingDelegation, WaitingReason, MAX_WATCHDOG_RETRIES,
    };

    static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

    const PING: Duration = Duration::from_secs(20);
    // Reserva também as réplicas do líder: o wake cai na fila dele e nunca abre a CLI real.
    const LEADER_INSTANCES: u32 = 10;
    // O wake roda em task assíncrona do Tauri; a ausência dele só é afirmada depois desta janela.
    const WAKE_SETTLE: Duration = Duration::from_millis(400);
    const WAKE_TIMEOUT: Duration = Duration::from_secs(5);
    const TWO_STAGE_PLAN: &str = "Resumo\n#plano-pronto\n#lote 1|Base|Base pronta\n#lote 2|Tela|Tela pronta";

    struct World {
        app: tauri::App,
        dir: std::path::PathBuf,
        events: Arc<Mutex<Vec<Value>>>,
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn world() -> World {
        let dir = crate::test_dirs::temp_dir().join(format!(
            "vokia-orchestration-continuity-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::SeqCst)
        ));
        let app = build_app(&dir);
        let events: Arc<Mutex<Vec<Value>>> = Arc::default();
        let sink = events.clone();
        app.handle().listen(EVENT_NAME, move |event| {
            if let Ok(value) = serde_json::from_str::<Value>(event.payload()) {
                sink.lock().unwrap().push(value);
            }
        });
        World { app, dir, events }
    }

    impl World {
        fn state(&self) -> tauri::State<'_, AppState> {
            self.app.state::<AppState>()
        }

        fn team(&self) -> Team {
            self.app.state::<AgentRegistry>().team().expect("time padrão")
        }

        fn db(&self) -> &crate::db::Db {
            self.app.state::<DbState>().inner().db().expect("banco aberto")
        }

        fn project(&self) -> i64 {
            self.db()
                .insert_project(&NewProject {
                    name: "continuidade",
                    symbol: "folder",
                    description: "",
                    path: &self.dir.to_string_lossy(),
                    origin_kind: "folder",
                    origin_repo: None,
                })
                .expect("projeto")
                .id
        }

        fn card(&self, project_id: i64, column: &str) -> String {
            let id = self
                .db()
                .create_card(
                    project_id,
                    &NewCard {
                        title: "Card em execução".to_string(),
                        description: None,
                        origin: "usuario".to_string(),
                        links: Vec::new(),
                    },
                )
                .expect("card")
                .id;
            self.db().advance_card(project_id, &id, column).expect("coluna inicial");
            id
        }

        fn owned_by(&self, project_id: i64, item: &str, owner: &Agent) {
            self.db()
                .set_backlog_responsible(project_id, item, owner, &self.team(), None)
                .expect("responsável do card");
        }

        fn save_plan(&self, project_id: i64, item: &str, plan: ItemPlanInput) {
            self.db().save_item_plan(project_id, item, &plan).expect("plano gravado");
        }

        fn propose_plan(&self, project_id: i64, item: &str) {
            self.save_plan(
                project_id,
                item,
                ItemPlanInput {
                    state: "proposto".to_string(),
                    proposal: Some(TWO_STAGE_PLAN.to_string()),
                    plan: None,
                    agent: Some("argo".to_string()),
                    public_id: None,
                },
            );
        }

        fn check(&self, project_id: i64, item: &str, criterion: &str) {
            self.db()
                .set_artifact_criterion(project_id, &format!("plano-{item}"), criterion, true)
                .expect("critério marcado");
        }

        fn column(&self, project_id: i64, item: &str) -> Option<String> {
            self.db().read_card(project_id, item).expect("card").column
        }

        fn activities(&self, project_id: i64, item: &str) -> Vec<String> {
            self.db()
                .read_card(project_id, item)
                .expect("card")
                .activity
                .into_iter()
                .map(|entry| entry.text)
                .collect()
        }

        fn events_of(&self, kind: &str) -> Vec<Value> {
            self.events
                .lock()
                .unwrap()
                .iter()
                .filter(|event| event["type"] == kind)
                .cloned()
                .collect()
        }

        fn settled(&self) -> Vec<(u64, String)> {
            let mut settled: Vec<(u64, String)> = self
                .events_of("request-settled")
                .iter()
                .map(|event| {
                    (
                        event["runId"].as_u64().expect("runId"),
                        event["outcome"].as_str().expect("outcome").to_string(),
                    )
                })
                .collect();
            settled.sort();
            settled
        }

        fn errors(&self) -> Vec<String> {
            self.events_of("error")
                .iter()
                .map(|event| event["message"].as_str().unwrap_or_default().to_string())
                .collect()
        }

        fn open_branches(&self, project_id: i64, item: &str, count: u32) {
            self.state()
                .flow
                .lock()
                .unwrap()
                .open_branches
                .insert((project_id, item.to_string()), count);
        }

        fn branch_count(&self, project_id: i64, item: &str) -> Option<u32> {
            self.state()
                .flow
                .lock()
                .unwrap()
                .open_branches
                .get(&(project_id, item.to_string()))
                .copied()
        }

        // Líder parado em Waiting com a sessão reservada: o wake entra na fila dele, observável e sem rodar a CLI.
        fn hold_leader_waiting(&self, project_id: i64, leader: &Agent) {
            let state = self.state();
            let mut flow = state.flow.lock().unwrap();
            for n in 1..=LEADER_INSTANCES {
                let instance = if n == 1 { leader.clone() } else { replica_id(leader, n) };
                flow.pending.insert(SessionKey { project_id, agent: instance.clone() }, VecDeque::new());
                flow.agent_states.insert((project_id, instance), AgentState::Waiting);
            }
        }

        fn mark_busy(&self, project_id: i64, agent: &Agent) {
            self.state()
                .flow
                .lock()
                .unwrap()
                .agent_states
                .insert((project_id, agent.clone()), AgentState::Thinking);
        }

        fn leader_queue(&self, project_id: i64, leader: &Agent) -> Vec<String> {
            let state = self.state();
            let flow = state.flow.lock().unwrap();
            flow.pending
                .iter()
                .filter(|(key, _)| key.project_id == project_id && base_agent(&key.agent) == *leader)
                .flat_map(|(_, queue)| queue.iter().map(|job| job.text.clone()))
                .collect()
        }

        async fn wait_wake(&self, project_id: i64, leader: &Agent) -> Vec<String> {
            let deadline = Instant::now() + WAKE_TIMEOUT;
            loop {
                let queued = self.leader_queue(project_id, leader);
                if !queued.is_empty() || Instant::now() >= deadline {
                    return queued;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        }

        async fn queue_after_settle(&self, project_id: i64, leader: &Agent) -> Vec<String> {
            tokio::time::sleep(WAKE_SETTLE).await;
            self.leader_queue(project_id, leader)
        }

        fn register_delegation(&self, delegation: ActiveDelegation) {
            let key = (delegation.project_id, delegation.to_agent.clone(), delegation.item_id.clone());
            self.state().flow.lock().unwrap().active_delegations.insert(key, delegation);
        }

        fn delegation_of(&self, project_id: i64, agent: &Agent, item: &str) -> Option<(u32, Duration)> {
            let state = self.state();
            let flow = state.flow.lock().unwrap();
            flow.active_delegations
                .get(&(project_id, agent.clone(), Some(item.to_string())))
                .map(|entry| (entry.retries, entry.created_at.elapsed()))
        }

        fn run_session(&self, project_id: i64, agent: &Agent, item: &str, agent_state: AgentState) {
            let state = self.state();
            let mut flow = state.flow.lock().unwrap();
            let key = SessionKey { project_id, agent: agent.clone() };
            flow.pending.insert(key.clone(), VecDeque::new());
            flow.running.insert(key, item.to_string());
            flow.agent_states.insert((project_id, agent.clone()), agent_state);
        }

        fn open_decision_for(&self, project_id: i64, agent: &Agent, item: Option<&str>) {
            self.state().decisions.lock().unwrap().insert(
                500,
                PendingDecision {
                    agent: agent.clone(),
                    project_id,
                    kind: DecisionKind::Pergunta,
                    title: "Qual caminho?".to_string(),
                    request: "pedido".to_string(),
                    item_id: item.map(str::to_string),
                    options: Vec::new(),
                    detail: String::new(),
                    questions: Vec::new(),
                    channel_id: None,
                    room_id: None,
                },
            );
        }

        fn defer(&self, project_id: i64, agent: &Agent, item: Option<&str>, batch: Option<u64>, runs: &[u64], outcome: RequestOutcome) {
            settle_or_defer_runs(self.app.handle(), &self.state(), project_id, agent, item, batch, runs, outcome)
                .expect("settlement registrado");
        }

        fn flush_card(&self, project_id: i64, item: &str) {
            flush_card_settlements_if_settled(self.app.handle(), &self.state(), project_id, item, None);
        }
    }

    fn flint() -> Agent {
        Agent::from_stored("flint").expect("flint")
    }

    fn activated(project_id: i64, agent: &Agent, item: &str, age: Duration) -> ActiveDelegation {
        ActiveDelegation {
            project_id,
            to_agent: agent.clone(),
            item_id: Some(item.to_string()),
            created_at: Instant::now().checked_sub(age).expect("relógio monotônico"),
            ping_interval: PING,
            activated: true,
            retries: 0,
            batch: None,
        }
    }

    fn batch(project_id: i64, leader: &Agent, item: Option<&str>, pending: usize) -> Batch {
        Batch {
            project_id,
            leader: leader.clone(),
            objective: "Entregar os ramos".to_string(),
            variables: Vec::new(),
            channel_id: None,
            item_id: item.map(str::to_string),
            pending,
            results: Vec::new(),
            usages: Vec::new(),
            activities: Vec::new(),
            dispatched: Vec::new(),
            started: Vec::new(),
            returned: Vec::new(),
            counters: Default::default(),
            returns_to: None,
        }
    }

    fn branch<'a>(item: &'a str, reply_to: Option<&'a Agent>) -> BranchOutcome<'a> {
        BranchOutcome {
            item_id: Some(item),
            channel_id: None,
            stopped: None,
            paused: false,
            parallel: true,
            batch: None,
            parallel_result: None,
            reply_to,
            awaits_return: false,
            planning: false,
            feedback: false,
            interrupted_by_user: false,
            serial_worker: None,
        }
    }

    fn tool(call_id: &str) -> ToolActivity {
        ToolActivity {
            call_id: call_id.to_string(),
            name: "Read".to_string(),
            category: ToolCategory::Read,
            target: format!("src/{call_id}.rs"),
            status: ToolStatus::Ok,
            description: None,
            added: None,
            removed: None,
            change: None,
            duration_ms: None,
            detail: None,
            result: None,
            exit_code: None,
            args: None,
        }
    }

    fn step(id: &str) -> TurnPlanStep {
        TurnPlanStep {
            id: id.to_string(),
            text: format!("etapa {id}"),
            active_text: None,
            status: TurnPlanStepStatus::Pending,
        }
    }

    async fn end_flow(world: &World, project_id: i64, item: &str, finished: bool) {
        validation::on_flow_end(
            world.app.handle(),
            &world.state(),
            &world.team(),
            project_id,
            item,
            &Agent::argo(),
            finished,
        )
        .await
        .expect("fim do fluxo");
    }

    #[tokio::test]
    async fn fim_do_fluxo_com_criterio_do_plano_pendente_nao_leva_o_card_para_in_review() {
        for initial in ["In progress", "In review"] {
            let world = world();
            let project = world.project();
            let item = world.card(project, initial);
            world.propose_plan(project, &item);
            world.check(project, &item, "c1");

            end_flow(&world, project, &item, true).await;

            assert_eq!(world.column(project, &item).as_deref(), Some("In progress"), "coluna inicial {initial}");
            let last = world.activities(project, &item).pop().unwrap_or_default();
            assert!(
                last.starts_with(&format!("Validação final de {item} não aberta: critério '")) && last.ends_with("não marcado."),
                "atividade: {last}"
            );
        }
    }

    #[tokio::test]
    async fn fim_do_fluxo_com_todos_os_criterios_do_plano_marcados_vai_para_in_review() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        world.propose_plan(project, &item);
        world.check(project, &item, "c1");
        world.check(project, &item, "c2");

        end_flow(&world, project, &item, true).await;

        assert_eq!(world.column(project, &item).as_deref(), Some("In review"));
    }

    #[tokio::test]
    async fn ramo_que_parou_devolve_card_de_in_review_para_in_progress() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In review");

        end_flow(&world, project, &item, false).await;

        assert_eq!(world.column(project, &item).as_deref(), Some("In progress"));
        assert_eq!(
            world.activities(project, &item).pop(),
            Some(format!("Validação final de {item} não aberta: um ramo parou antes do fim."))
        );
    }

    #[tokio::test]
    async fn card_concluido_nao_sai_de_done_no_fim_do_fluxo() {
        for finished in [true, false] {
            let world = world();
            let project = world.project();
            let item = world.card(project, "In progress");
            world.db().close_card(project, &item, "usuario").expect("card concluído");
            let before = world.activities(project, &item);

            end_flow(&world, project, &item, finished).await;

            assert_eq!(world.column(project, &item).as_deref(), Some("Done"));
            assert_eq!(world.activities(project, &item), before);
        }
    }

    #[test]
    fn trabalho_pendente_do_card_considera_criterios_do_plano_e_etapas_abertas() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let pending = || validation::has_pending_card_work(world.app.handle(), project, &item);
        assert!(!pending(), "sem plano não há pendência");

        world.propose_plan(project, &item);
        assert!(pending());
        world.check(project, &item, "c1");
        assert!(pending());
        world.check(project, &item, "c2");
        assert!(!pending());

        world.save_plan(
            project,
            &item,
            serde_json::from_value(serde_json::json!({
                "state": "vinculado",
                "proposal": TWO_STAGE_PLAN,
                "plan": { "id": item, "name": "Plano", "meta": "aceito" },
                "agent": "argo",
            }))
            .expect("plano vinculado"),
        );
        assert!(pending(), "etapas do plano ainda abertas contam como pendência");
    }

    #[tokio::test]
    async fn ramo_paralelo_concluido_acorda_o_lider_com_o_resultado() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        let lumen = Agent::lumen();
        world.open_branches(project, &item, 1);
        world.hold_leader_waiting(project, &argo);
        let key = SessionKey { project_id: project, agent: lumen.clone() };
        let mut outcome = branch(&item, Some(&argo));
        outcome.parallel_result = Some("Botão entregue".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        let queued = world.wait_wake(project, &argo).await;
        let name = world.team().name_of(&lumen).to_string();
        assert_eq!(queued.len(), 1, "um único wake: {queued:?}");
        assert!(
            queued[0].starts_with(&format!("A delegação para {name} no card {item} foi concluída:\n\nBotão entregue\n\n")),
            "{}",
            queued[0]
        );
        assert_eq!(world.branch_count(project, &item), None);
    }

    #[tokio::test]
    async fn consulta_do_ember_no_card_volta_para_ele_antes_de_encerrar_o_pedido() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let ember = Agent::ember();
        let scout = Agent::from_stored("scout").expect("scout");
        world
            .db()
            .insert_message(project, Speaker::from(scout.clone()), Speaker::User, "Os arquivos não existem.", 1, None, Some(&item), None, None, None)
            .expect("resposta do consultado");
        world.open_branches(project, &item, 1);
        world.hold_leader_waiting(project, &ember);
        world.defer(project, &ember, Some(&item), None, &[91], RequestOutcome::Finished);
        let key = SessionKey { project_id: project, agent: scout };
        let mut outcome = branch(&item, Some(&ember));
        outcome.parallel = false;
        outcome.awaits_return = true;

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        let queued = world.wait_wake(project, &ember).await;
        assert_eq!(queued.len(), 1, "um único wake: {queued:?}");
        assert!(queued[0].contains("Os arquivos não existem."), "{}", queued[0]);
        assert!(world.settled().is_empty(), "o pedido só encerra depois do turno de quem consultou");
    }

    // Falha coberta: o consultado reparte a pergunta em lote e a junção abria uma revisão para o usuário; quem consultou
    // nunca recebia a resposta.
    #[tokio::test]
    async fn lote_aberto_por_quem_foi_consultado_volta_para_quem_consultou() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let ember = Agent::ember();
        let argo = Agent::from_stored("argo").expect("argo");
        world.hold_leader_waiting(project, &ember);
        let mut consulted = batch(project, &argo, Some(&item), 1);
        consulted.returns_to = Some(ember.clone());
        let id = open_batch(&world.state(), consulted).expect("lote");

        finish_item(world.app.handle(), &world.state(), &world.team(), Some(id), &Agent::from_stored("flint").expect("flint"), "A rota usa cache.".to_string(), None, None);

        let queued = world.wait_wake(project, &ember).await;
        assert!(queued.iter().any(|request| request.contains("A rota usa cache.")), "{queued:?}");
        assert!(world.state().decisions.lock().unwrap().is_empty(), "consulta não pede revisão ao usuário");
    }

    // Falhas cobertas: triagem que morre quando o Ember delega só a pesquisa do plano; Ember acordado à toa quando o
    // líder já gravou o plano.
    #[tokio::test]
    async fn planejamento_delegado_so_volta_ao_ember_quando_nao_deixa_plano() {
        for saved in [false, true] {
            let world = world();
            let project = world.project();
            let card = NewCard { title: "Triagem".to_string(), description: None, origin: "usuario".to_string(), links: Vec::new() };
            let item = world.db().create_card(project, &card).expect("card").id;
            let ember = Agent::ember();
            if saved {
                let plan = serde_json::from_value(serde_json::json!({ "state": "proposto", "proposal": "#plano-pronto\n#lote 1|A|B|C" })).unwrap();
                world.db().save_item_plan(project, &item, &plan).unwrap();
            }
            world.open_branches(project, &item, 1);
            world.hold_leader_waiting(project, &ember);
            world.defer(project, &ember, Some(&item), None, &[93], RequestOutcome::Finished);
            let key = SessionKey { project_id: project, agent: Agent::argo() };
            let mut outcome = branch(&item, Some(&ember));
            outcome.parallel = false;
            outcome.planning = true;

            release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

            if saved {
                assert!(world.queue_after_settle(project, &ember).await.is_empty());
                assert_eq!(world.settled(), [(93, "finished".to_string())]);
            } else {
                let queued = world.wait_wake(project, &ember).await;
                assert!(queued.len() == 1 && queued[0].contains("save_item_plan"), "{queued:?}");
                assert!(world.settled().is_empty(), "o pedido só encerra depois do turno do Ember");
            }
        }
    }

    #[tokio::test]
    async fn demanda_repassada_pelo_ember_encerra_sem_acorda_lo() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let ember = Agent::ember();
        world.open_branches(project, &item, 1);
        world.hold_leader_waiting(project, &ember);
        world.defer(project, &ember, Some(&item), None, &[92], RequestOutcome::Finished);
        let key = SessionKey { project_id: project, agent: Agent::argo() };
        let mut outcome = branch(&item, Some(&ember));
        outcome.parallel = false;

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        assert!(world.queue_after_settle(project, &ember).await.is_empty());
        assert_eq!(world.settled(), [(92, "finished".to_string())]);
    }

    #[tokio::test]
    async fn delegacao_sem_card_que_falha_acorda_o_ember() {
        let world = world();
        let project = world.project();
        let ember = Agent::ember();
        world.hold_leader_waiting(project, &ember);
        let key = SessionKey { project_id: project, agent: Agent::argo() };
        let mut outcome = notice(&ember);
        outcome.feedback = false;
        outcome.parallel = false;
        outcome.stopped = Some("conexão caiu".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        assert_eq!(world.queue_after_settle(project, &ember).await.len(), 1);
    }

    fn notice<'a>(reply_to: &'a Agent) -> BranchOutcome<'a> {
        BranchOutcome {
            item_id: None,
            channel_id: None,
            stopped: None,
            paused: false,
            parallel: true,
            batch: None,
            parallel_result: None,
            reply_to: Some(reply_to),
            awaits_return: false,
            planning: false,
            feedback: true,
            interrupted_by_user: false,
            serial_worker: None,
        }
    }

    #[tokio::test]
    async fn aviso_concluido_devolve_a_resposta_ao_ember_mesmo_ocupado() {
        let world = world();
        let project = world.project();
        let ember = Agent::ember();
        let lumen = Agent::lumen();
        world.hold_leader_waiting(project, &ember);
        let key = SessionKey { project_id: project, agent: lumen.clone() };
        let mut outcome = notice(&ember);
        outcome.parallel_result = Some("Oi!".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        let name = world.team().name_of(&lumen).to_string();
        assert_eq!(world.wait_wake(project, &ember).await, [format!("{name} respondeu ao seu aviso:\n\nOi!")]);
    }

    #[tokio::test]
    async fn aviso_interrompido_avisa_quem_avisou() {
        let world = world();
        let project = world.project();
        let argo = Agent::argo();
        let lumen = Agent::lumen();
        world.hold_leader_waiting(project, &argo);
        let key = SessionKey { project_id: project, agent: lumen.clone() };
        let mut outcome = notice(&argo);
        outcome.stopped = Some("conexão caiu".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        let name = world.team().name_of(&lumen).to_string();
        assert_eq!(world.wait_wake(project, &argo).await, [format!("O aviso para {name} foi interrompido: conexão caiu.")]);
    }

    #[tokio::test]
    async fn aviso_em_card_devolve_resposta_na_thread_do_card_com_feedback() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        let ember = Agent::ember();
        world.open_branches(project, &item, 2);
        world.hold_leader_waiting(project, &argo);
        let key = SessionKey { project_id: project, agent: ember.clone() };
        let mut outcome = notice(&argo);
        outcome.item_id = Some(&item);
        outcome.channel_id = None;
        outcome.parallel_result = Some("Registrado no T1.".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        let name = world.team().name_of(&ember).to_string();
        assert_eq!(
            world.wait_wake(project, &argo).await,
            [format!("{name} respondeu ao seu aviso:\n\nRegistrado no T1.")]
        );
        let state = world.state();
        let flow = state.flow.lock().unwrap();
        let queued = flow
            .pending
            .get(&SessionKey { project_id: project, agent: argo.clone() })
            .and_then(|queue| queue.front())
            .expect("retorno do aviso na fila do remetente");
        assert_eq!(queued.context.item_id.as_deref(), Some(item.as_str()));
        assert_eq!(queued.context.channel_id, None);
        assert!(queued.context.feedback, "retorno de aviso não deve encerrar nem mexer em open_branches");
        assert_eq!(
            flow.open_branches.get(&(project, item.clone())).copied(),
            Some(2),
            "aviso não pode decrementar open_branches do card"
        );
    }

    #[test]
    fn lembrete_de_pendencias_repete_quando_ha_progresso_e_para_quando_estagna() {
        let mut flow = FlowQueue::default();
        let step1 = vec!["c2: Lote 2".to_string(), "c3: Validação".to_string(), "2 etapa(s) aberta(s)".to_string()];
        let step2 = vec!["c3: Validação".to_string(), "1 etapa(s) aberta(s)".to_string()];

        assert!(flow.record_progress_reminder(1, "T1", &step1), "primeiro lembrete após lote 1");
        assert!(flow.record_progress_reminder(1, "T1", &step2), "novo lembrete após concluir lote 2 (progresso real)");
        assert!(!flow.record_progress_reminder(1, "T1", &step2), "sem progresso entre turnos, não repete o lembrete");
        assert!(!flow.record_progress_reminder(1, "T1", &[]), "sem pendências não lembra");

        flow.close_order(1, "T1");
        assert!(flow.record_progress_reminder(1, "T1", &step2), "nova ordem do usuário zera o histórico de lembretes");
    }

    #[tokio::test]
    async fn aviso_em_card_concluido_nao_acorda_remetente() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In review");
        world.db().close_card(project, &item, "usuario").unwrap();
        let argo = Agent::argo();
        let ember = Agent::ember();
        world.hold_leader_waiting(project, &argo);
        let key = SessionKey { project_id: project, agent: ember.clone() };
        let mut outcome = notice(&argo);
        outcome.item_id = Some(&item);
        outcome.parallel_result = Some("Tarde demais.".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        assert!(
            world.queue_after_settle(project, &argo).await.is_empty(),
            "aviso em card já Done deve ser descartado pelo wake_gate"
        );
    }

    #[tokio::test]
    async fn retorno_de_aviso_com_submit_for_review_executa_validacao_final() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        mark_flow_end(&world.state(), project, &item, &argo).unwrap();
        let key = SessionKey { project_id: project, agent: argo.clone() };
        let outcome = BranchOutcome {
            item_id: Some(&item),
            channel_id: None,
            stopped: None,
            paused: false,
            parallel: false,
            batch: None,
            parallel_result: None,
            reply_to: None,
            awaits_return: false,
            planning: false,
            feedback: true,
            interrupted_by_user: false,
            serial_worker: None,
        };

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        assert_eq!(
            world.db().read_card(project, &item).unwrap().column.as_deref(),
            Some("In review"),
            "retorno de aviso que chamou submit_for_review deve disparar on_flow_end"
        );
    }

    #[tokio::test]
    async fn delegacao_serial_em_worker_acorda_lider_quando_ha_etapas_pendentes() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        let lumen = Agent::lumen();
        let plan = format!(
            "#lote 1|Lote 1|Meta 1|Tarefa 1\n#roteiro 1|quem:{lumen}\n#lote 2|Lote 2|Meta 2|Tarefa 2\n#roteiro 2|quem:vigil"
        );
        world.save_plan(
            project,
            &item,
            ItemPlanInput {
                state: "proposto".to_string(),
                proposal: Some(plan),
                plan: None,
                agent: Some("ember".to_string()),
                public_id: None,
            },
        );
        world.db().approve_proposed_plan(project, &item).unwrap();
        world.open_branches(project, &item, 1);
        world.hold_leader_waiting(project, &argo);
        let key = SessionKey { project_id: project, agent: argo.clone() };
        let outcome = BranchOutcome {
            item_id: Some(&item),
            channel_id: None,
            stopped: None,
            paused: false,
            parallel: false,
            batch: None,
            parallel_result: None,
            reply_to: None,
            awaits_return: false,
            planning: false,
            feedback: false,
            interrupted_by_user: false,
            serial_worker: Some(&lumen),
        };

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        let queued = world.wait_wake(project, &argo).await;
        assert_eq!(queued.len(), 1, "líder deve ser acordado mesmo sem flow.ordered");
        assert!(
            queued[0].contains(&format!("no card {item} foi concluída")),
            "esperava wake de conclusão de delegação para o líder, veio: {}",
            queued[0]
        );
    }

    #[test]
    fn persistencia_preserva_ordered_e_reminded_entre_reinicios() {
        let world = world();
        let project = world.project();
        let state = world.state();
        {
            let mut flow = state.flow.lock().unwrap();
            flow.ordered.insert((project, "T1".to_string()));
            assert!(flow.record_progress_reminder(project, "T1", &["c2: Lote 2".to_string()]));
        }

        save_pending(world.app.handle(), &state).unwrap();
        {
            let flow = state.flow.lock().unwrap();
            assert!(flow.ordered.is_empty());
            assert!(flow.reminded.is_empty());
        }

        restore_pending(world.app.handle()).unwrap();
        let mut flow = state.flow.lock().unwrap();
        assert!(flow.ordered.contains(&(project, "T1".to_string())));
        assert!(
            !flow.record_progress_reminder(project, "T1", &["c2: Lote 2".to_string()]),
            "histórico de pendências lembradas deve sobreviver ao reinício"
        );
        assert!(
            flow.record_progress_reminder(project, "T1", &["c3: Validação".to_string()]),
            "progresso após o reinício deve permitir novo lembrete"
        );
    }

    #[tokio::test]
    async fn ramo_interrompido_acorda_o_lider_para_retomar_a_etapa() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        let lumen = Agent::lumen();
        world.open_branches(project, &item, 2);
        world.hold_leader_waiting(project, &argo);
        let key = SessionKey { project_id: project, agent: lumen.clone() };
        let mut outcome = branch(&item, Some(&argo));
        outcome.stopped = Some("conexão caiu".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        let name = world.team().name_of(&lumen).to_string();
        assert_eq!(
            world.wait_wake(project, &argo).await,
            [format!(
                "A delegação para {name} no card {item} foi interrompida: conexão caiu. Avalie o estado atual, retome ou redelegue a etapa pendente."
            )]
        );
        assert_eq!(world.branch_count(project, &item), Some(1));
    }

    #[tokio::test]
    async fn ramo_pausado_por_limite_nao_acorda_o_lider() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        world.open_branches(project, &item, 2);
        world.hold_leader_waiting(project, &argo);
        let key = SessionKey { project_id: project, agent: Agent::lumen() };
        let mut outcome = branch(&item, Some(&argo));
        outcome.stopped = Some("limite de uso".to_string());
        outcome.paused = true;

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        assert!(world.queue_after_settle(project, &argo).await.is_empty());
    }

    #[tokio::test]
    async fn decisao_aberta_do_lider_impede_wake_automatico() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        world.open_branches(project, &item, 1);
        world.hold_leader_waiting(project, &argo);
        world.open_decision_for(project, &argo, None);
        let key = SessionKey { project_id: project, agent: Agent::lumen() };
        let mut outcome = branch(&item, Some(&argo));
        outcome.parallel_result = Some("feito".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        assert!(world.queue_after_settle(project, &argo).await.is_empty());
    }

    #[tokio::test]
    async fn lider_ocupado_nao_recebe_wake_duplicado() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        world.open_branches(project, &item, 1);
        world.hold_leader_waiting(project, &argo);
        world.mark_busy(project, &argo);
        let key = SessionKey { project_id: project, agent: Agent::lumen() };
        let mut outcome = branch(&item, Some(&argo));
        outcome.parallel_result = Some("feito".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        assert!(world.queue_after_settle(project, &argo).await.is_empty());
    }

    #[test]
    fn delegacao_ativada_com_agente_trabalhando_segue_monitorada_sem_erro() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let lumen = Agent::lumen();
        world.open_branches(project, &item, 1);
        world.run_session(project, &lumen, &item, AgentState::Thinking);
        world.register_delegation(activated(project, &lumen, &item, PING + Duration::from_secs(5)));

        sweep_silent_delegations(world.app.handle());

        let (retries, elapsed) = world.delegation_of(project, &lumen, &item).expect("segue monitorada");
        assert_eq!(retries, 0);
        assert!(elapsed < PING, "o relógio recomeça enquanto o agente trabalha");
        assert!(world.errors().is_empty());
    }

    #[tokio::test]
    async fn delegacao_ativada_interrompida_reenvia_e_depois_escala_ao_lider() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        let lumen = Agent::lumen();
        world.owned_by(project, &item, &argo);
        world.open_branches(project, &item, 1);
        world.hold_leader_waiting(project, &argo);
        world.defer(project, &argo, Some(&item), None, &[71], RequestOutcome::Finished);
        world.register_delegation(activated(project, &lumen, &item, PING + Duration::from_secs(1)));

        sweep_silent_delegations(world.app.handle());

        assert_eq!(world.delegation_of(project, &lumen, &item).map(|(retries, _)| retries), Some(1));
        assert!(world.errors().is_empty());
        assert!(world.settled().is_empty());

        {
            let state = world.state();
            let mut flow = state.flow.lock().unwrap();
            let entry = flow
                .active_delegations
                .get_mut(&(project, lumen.clone(), Some(item.clone())))
                .expect("delegação ainda monitorada");
            entry.retries = MAX_WATCHDOG_RETRIES;
            entry.created_at = Instant::now().checked_sub(PING + Duration::from_secs(1)).unwrap();
        }
        sweep_silent_delegations(world.app.handle());

        let message = format!("O agente {} interrompeu a delegação do card {item} sem concluir.", lumen.as_str());
        assert!(world.delegation_of(project, &lumen, &item).is_none());
        assert_eq!(world.errors(), [message.clone()]);
        assert_eq!(world.branch_count(project, &item), None);
        assert_eq!(world.settled(), [(71, "failed".to_string())]);
        let queued = world.wait_wake(project, &argo).await;
        assert_eq!(queued.len(), 1, "{queued:?}");
        assert!(queued[0].contains(&format!("no card {item} parou de responder: {message}")), "{}", queued[0]);
    }

    #[test]
    fn delegacao_ativada_sem_ramo_nem_sessao_sai_sem_falso_positivo() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let lumen = Agent::lumen();
        world.register_delegation(activated(project, &lumen, &item, PING + Duration::from_secs(1)));

        sweep_silent_delegations(world.app.handle());

        assert!(world.delegation_of(project, &lumen, &item).is_none());
        assert!(world.errors().is_empty());
    }

    #[tokio::test]
    async fn parar_a_task_encerra_delegacao_ativada_sem_alarme_do_watchdog() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let lumen = Agent::lumen();
        let argo = Agent::argo();
        world.open_branches(project, &item, 1);
        world.register_delegation(activated(project, &lumen, &item, PING + Duration::from_secs(1)));
        world.state().flow.lock().unwrap().defer_wake(project, argo.clone(), wake(&argo, &lumen, Some(&item), "retome"));

        let stopped = stop_task_flow(world.app.handle(), &world.state(), project, &item).await.unwrap();
        sweep_silent_delegations(world.app.handle());

        assert!(stopped);
        assert!(world.delegation_of(project, &lumen, &item).is_none());
        assert_eq!(world.branch_count(project, &item), None);
        assert!(world.errors().is_empty());
        assert_eq!(world.column(project, &item).as_deref(), Some("Ready"), "card parado sai de execução");
        assert_eq!(world.activities(project, &item).last().map(String::as_str), Some("Execução interrompida pelo usuário."));
        assert!(world.state().flow.lock().unwrap().deferred_wakes.is_empty(), "aviso do card parado não volta");
    }

    #[test]
    fn etapa_com_delegacao_ativada_mas_agente_parado_nao_conta_como_andando() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        world.register_delegation(activated(project, &flint(), &item, Duration::ZERO));

        assert!(!stage_is_moving(&world.state(), project, &item, &Agent::lumen()));

        world.run_session(project, &flint(), "outro-card", AgentState::Thinking);
        assert!(stage_is_moving(&world.state(), project, &item, &Agent::lumen()));
    }

    #[test]
    fn request_settled_do_card_fica_adiado_ate_o_ultimo_ramo_fechar() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        world.open_branches(project, &item, 2);

        world.defer(project, &Agent::argo(), Some(&item), None, &[11], RequestOutcome::Finished);
        assert!(world.settled().is_empty());

        close_branch(&world.state(), project, &item, false);
        world.flush_card(project, &item);
        assert!(world.settled().is_empty(), "ainda resta um ramo aberto");

        close_branch(&world.state(), project, &item, false);
        world.flush_card(project, &item);
        world.flush_card(project, &item);
        assert_eq!(world.settled(), [(11, "finished".to_string())]);
    }

    #[test]
    fn request_settled_sem_ramo_nem_lote_aberto_sai_na_hora() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");

        world.defer(project, &Agent::argo(), Some(&item), None, &[12, 13], RequestOutcome::Finished);
        world.defer(project, &Agent::argo(), None, None, &[14], RequestOutcome::Paused);

        assert_eq!(
            world.settled(),
            [(12, "finished".to_string()), (13, "finished".to_string()), (14, "paused".to_string())]
        );
    }

    #[test]
    fn run_adiado_mais_de_uma_vez_sai_uma_vez_com_o_pior_desfecho() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        world.open_branches(project, &item, 1);

        for outcome in [RequestOutcome::Finished, RequestOutcome::Paused, RequestOutcome::Finished] {
            world.defer(project, &argo, Some(&item), None, &[21], outcome);
        }
        world.defer(project, &argo, Some(&item), None, &[22], RequestOutcome::Finished);
        close_branch(&world.state(), project, &item, false);
        world.flush_card(project, &item);

        assert_eq!(world.settled(), [(21, "paused".to_string()), (22, "finished".to_string())]);
    }

    #[test]
    fn falha_marcada_no_adiado_propaga_no_flush() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        world.open_branches(project, &item, 1);
        world.defer(project, &Agent::argo(), Some(&item), None, &[31], RequestOutcome::Finished);

        mark_deferred_failed(&world.state(), project, Some(&item), None);
        close_branch(&world.state(), project, &item, true);
        world.flush_card(project, &item);

        assert_eq!(world.settled(), [(31, "failed".to_string())]);
    }

    #[tokio::test]
    async fn release_branch_do_ultimo_ramo_libera_o_settlement_adiado() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        world.hold_leader_waiting(project, &argo);
        world.open_branches(project, &item, 2);
        world.defer(project, &argo, Some(&item), None, &[41], RequestOutcome::Finished);
        let key = SessionKey { project_id: project, agent: Agent::lumen() };

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, branch(&item, Some(&argo))).await;
        assert!(world.settled().is_empty(), "um ramo ainda aberto segura o settlement");

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, branch(&item, Some(&argo))).await;
        assert_eq!(world.settled(), [(41, "finished".to_string())]);
    }

    #[test]
    fn abandonar_o_fluxo_libera_adiados_e_jobs_da_fila_como_falha() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let lumen = Agent::lumen();
        world.open_branches(project, &item, 1);
        world.defer(project, &lumen, Some(&item), None, &[51], RequestOutcome::Finished);
        let key = SessionKey { project_id: project, agent: lumen.clone() };
        world.state().flow.lock().unwrap().pending.insert(
            key.clone(),
            VecDeque::from([QueuedJob {
                db_id: None,
                text: "próximo".to_string(),
                context: RequestContext::new(Some(52), Some(item.clone()), None),
                queued_at: Instant::now(),
            }]),
        );

        abandon_flow(world.app.handle(), &world.state(), &key, Some(&item));

        assert_eq!(world.settled(), [(51, "failed".to_string()), (52, "failed".to_string())]);
        assert_eq!(world.branch_count(project, &item), None);
    }

    #[tokio::test]
    async fn parar_a_task_descarta_lotes_do_card_e_falha_os_adiados() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        world.open_branches(project, &item, 1);
        let batch_id = open_batch(&world.state(), batch(project, &argo, Some(&item), 2)).unwrap();
        world.defer(project, &argo, Some(&item), Some(batch_id), &[61], RequestOutcome::Finished);
        world.state().flow.lock().unwrap().deferred_batch_settlements.insert(
            batch_id,
            vec![DeferredSettlement { run_id: 62, project_id: project, outcome: RequestOutcome::Finished }],
        );

        stop_task_flow(world.app.handle(), &world.state(), project, &item).await.unwrap();

        assert!(!is_batch_open(&world.state(), batch_id));
        assert_eq!(world.settled(), [(61, "failed".to_string()), (62, "failed".to_string())]);
        let state = world.state();
        let flow = state.flow.lock().unwrap();
        assert!(flow.deferred_card_settlements.is_empty());
        assert!(flow.deferred_batch_settlements.is_empty());
    }

    #[test]
    fn lote_sem_card_segura_o_settlement_ate_a_juncao() {
        let world = world();
        let project = world.project();
        let argo = Agent::argo();
        world.hold_leader_waiting(project, &argo);
        let batch_id = open_batch(&world.state(), batch(project, &argo, None, 1)).unwrap();

        world.defer(project, &Agent::lumen(), None, Some(batch_id), &[81], RequestOutcome::Finished);
        assert!(world.settled().is_empty());

        seal_batch(world.app.handle(), &world.state(), batch_id);

        assert_eq!(world.settled(), [(81, "finished".to_string())]);
        let progress = world.events_of("batch-progress");
        assert_eq!(progress.last().expect("placar final")["done"], true);
        assert!(progress.iter().all(|event| event.get("itemId").is_none()));
    }

    #[test]
    fn juncao_do_lote_do_card_agrega_uso_e_atividade_e_mantem_item_id_no_placar() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let team = world.team();
        let argo = Agent::argo();
        let lumen = Agent::lumen();
        world.hold_leader_waiting(project, &argo);
        let mut open = batch(project, &argo, Some(&item), 3);
        open.dispatched = vec![lumen.clone(), flint()];
        open.started = vec![lumen.clone(), flint()];
        let batch_id = open_batch(&world.state(), open).unwrap();
        world.defer(project, &argo, Some(&item), Some(batch_id), &[91], RequestOutcome::Finished);

        for (agent, text, thinking_ms, call_id, input, output) in
            [(lumen.clone(), "tela pronta", 100, "a", 10, 4), (flint(), "api pronta", 50, "b", 20, 6)]
        {
            finish_item(
                world.app.handle(),
                &world.state(),
                &team,
                Some(batch_id),
                &agent,
                text.to_string(),
                Some(TurnActivity { thinking_ms: Some(thinking_ms), tools: vec![tool(call_id)], ..Default::default() }),
                Some(TurnUsage { input_tokens: Some(input), output_tokens: Some(output), ..Default::default() }),
            );
        }
        assert!(world.settled().is_empty(), "o despacho do líder ainda segura o lote");
        seal_batch(world.app.handle(), &world.state(), batch_id);

        let progress = world.events_of("batch-progress");
        assert_eq!(progress.len(), 3);
        assert!(progress.iter().all(|event| event["itemId"] == item.as_str()));
        assert_eq!(progress[0]["returned"], 1);
        assert_eq!(progress[2]["done"], true);
        let join = world
            .events_of("message")
            .into_iter()
            .find(|event| event["from"] == argo.as_str() && event["itemId"] == item.as_str())
            .expect("mensagem da junção");
        assert_eq!(join["usage"]["inputTokens"], 30);
        assert_eq!(join["usage"]["outputTokens"], 10);
        assert_eq!(join["activity"]["thinkingMs"], 150);
        let tools: Vec<&str> = join["activity"]["tools"]
            .as_array()
            .expect("ferramentas")
            .iter()
            .map(|tool| tool["callId"].as_str().unwrap())
            .collect();
        assert_eq!(tools, ["a", "b"]);
        assert_eq!(world.settled(), [(91, "finished".to_string())]);
    }

    #[test]
    fn soma_de_uso_do_lote_ignora_vazios_custo_invalido_e_marca_fallback() {
        assert_eq!(merge_batch_usage(&[]), None);
        assert_eq!(merge_batch_usage(&[TurnUsage::default(), TurnUsage::default()]), None);

        let merged = merge_batch_usage(&[
            TurnUsage {
                provider: Some("  ".to_string()),
                input_tokens: Some(10),
                output_tokens: Some(5),
                context_tokens: Some(100),
                context_window: Some(200_000),
                cost_usd: Some(0.5),
                is_fallback: Some(false),
                duration_ms: Some(1_000),
                ..Default::default()
            },
            TurnUsage {
                provider: Some("claude".to_string()),
                model: Some("opus".to_string()),
                input_tokens: Some(20),
                output_tokens: Some(7),
                cached_input_tokens: Some(3),
                context_tokens: Some(150),
                cost_usd: Some(f64::NAN),
                is_fallback: Some(true),
                duration_ms: Some(500),
                ..Default::default()
            },
        ])
        .expect("uso agregado");

        assert_eq!(merged.provider.as_deref(), Some("claude"));
        assert_eq!(merged.model.as_deref(), Some("opus"));
        assert_eq!(merged.input_tokens, Some(30));
        assert_eq!(merged.output_tokens, Some(12));
        assert_eq!(merged.cached_input_tokens, Some(3));
        assert_eq!(merged.cache_write_tokens, None);
        assert_eq!(merged.context_tokens, Some(150));
        assert_eq!(merged.context_window, Some(200_000));
        assert_eq!(merged.cost_usd, Some(0.5));
        assert_eq!(merged.is_fallback, Some(true));
        assert_eq!(merged.duration_ms, Some(1_500));

        let primary_only = merge_batch_usage(&[TurnUsage { is_fallback: Some(false), ..Default::default() }]);
        assert_eq!(primary_only.and_then(|usage| usage.is_fallback), Some(false));
    }

    #[test]
    fn atividade_do_lote_concatena_ferramentas_pensamento_e_planos() {
        assert_eq!(merge_batch_activity(&[]), None);
        assert_eq!(merge_batch_activity(&[TurnActivity::default()]), None);

        let merged = merge_batch_activity(&[
            TurnActivity {
                thinking_ms: Some(100),
                thinking_text: Some(" pensei A ".to_string()),
                tools: vec![tool("a")],
                current_step_label: Some("Lendo".to_string()),
                plan: Some(TurnPlan { explanation: None, steps: vec![step("1")] }),
                user_reply: None,
                partial_text: None,
            },
            TurnActivity {
                thinking_ms: Some(50),
                thinking_text: Some("   ".to_string()),
                tools: vec![tool("b")],
                current_step_label: Some(" ".to_string()),
                plan: Some(TurnPlan { explanation: Some("porque".to_string()), steps: vec![step("2")] }),
                user_reply: None,
                partial_text: None,
            },
            TurnActivity {
                thinking_text: Some("pensei C".to_string()),
                current_step_label: Some("Testando".to_string()),
                ..Default::default()
            },
        ])
        .expect("atividade agregada");

        assert_eq!(merged.tools, [tool("a"), tool("b")]);
        assert_eq!(merged.thinking_ms, Some(150));
        assert_eq!(merged.thinking_text.as_deref(), Some("pensei A\n\npensei C"));
        assert_eq!(merged.current_step_label.as_deref(), Some("Testando"));
        assert_eq!(
            merged.plan,
            Some(TurnPlan { explanation: Some("porque".to_string()), steps: vec![step("1"), step("2")] })
        );
    }

    #[tokio::test]
    async fn wake_adiado_enquanto_lider_esta_ocupado_dispara_no_flush_deferred_wake() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        world.open_branches(project, &item, 1);
        world.hold_leader_waiting(project, &argo);
        world.mark_busy(project, &argo);
        let key = SessionKey { project_id: project, agent: Agent::lumen() };
        let mut outcome = branch(&item, Some(&argo));
        outcome.parallel_result = Some("lote 1 concluido".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        assert!(world.queue_after_settle(project, &argo).await.is_empty());
        assert!(
            world
                .state()
                .flow
                .lock()
                .unwrap()
                .deferred_wakes
                .contains_key(&(project, argo.clone())),
            "wake deveria ficar registrado em deferred_wakes"
        );

        batch::flush_deferred_wake(world.app.handle(), &world.state(), project, &argo);

        let queued = world.wait_wake(project, &argo).await;
        assert_eq!(queued.len(), 1, "{queued:?}");
        assert!(queued[0].contains("lote 1 concluido"), "{}", queued[0]);
        assert!(
            !world
                .state()
                .flow
                .lock()
                .unwrap()
                .deferred_wakes
                .contains_key(&(project, argo)),
            "deferred_wakes deve ser limpo após flush"
        );
    }

    #[tokio::test]
    async fn join_batch_com_human_gate_fim_e_etapas_pendentes_acorda_lider_sem_abrir_decisao() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        world.owned_by(project, &item, &argo);
        world.save_plan(
            project,
            &item,
            serde_json::from_value(serde_json::json!({
                "state": "vinculado",
                "proposal": TWO_STAGE_PLAN,
                "plan": { "id": item, "name": "Plano", "meta": "~10min" },
                "agent": "argo"
            }))
            .expect("ItemPlanInput"),
        );
        let mut orch = world.db().orchestration().expect("orquestracao");
        orch.settings.human_gate = "fim".to_string();
        world.db().save_settings(&orch.settings).expect("settings");
        world.hold_leader_waiting(project, &argo);
        world.open_branches(project, &item, 1);

        let batch_id = open_batch(&world.state(), batch(project, &argo, Some(&item), 1)).unwrap();
        batch::finish_item(
            world.app.handle(),
            &world.state(),
            &world.team(),
            Some(batch_id),
            &Agent::lumen(),
            "ramo concluido".to_string(),
            None,
            None,
        );

        let queued = world.wait_wake(project, &argo).await;
        assert_eq!(queued.len(), 1, "{queued:?}");
        assert!(queued[0].contains("Consolide os resultados"), "{}", queued[0]);
        assert!(
            world.state().decisions.lock().unwrap().is_empty(),
            "não deve abrir decisão de fim enquanto houver etapas pendentes"
        );
    }

    fn wake(leader: &Agent, from: &Agent, item: Option<&str>, text: &str) -> DeferredWake {
        DeferredWake {
            leader: leader.clone(),
            from_agent: from.clone(),
            item_id: item.map(str::to_string),
            channel_id: None,
            text: text.to_string(),
            feedback: false,
        }
    }

    async fn wait_queue_len(world: &World, project_id: i64, leader: &Agent, len: usize) -> Vec<String> {
        let deadline = Instant::now() + WAKE_TIMEOUT;
        loop {
            let queued = world.leader_queue(project_id, leader);
            if queued.len() >= len || Instant::now() >= deadline {
                return queued;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }

    #[tokio::test]
    async fn ramo_parado_pelo_usuario_nao_acorda_o_lider() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        world.open_branches(project, &item, 2);
        world.hold_leader_waiting(project, &argo);
        let key = SessionKey { project_id: project, agent: Agent::lumen() };
        let mut outcome = branch(&item, Some(&argo));
        outcome.stopped = Some("interrompido pelo usuário".to_string());
        outcome.interrupted_by_user = true;

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        assert!(world.queue_after_settle(project, &argo).await.is_empty());
        assert!(world.state().flow.lock().unwrap().deferred_wakes.is_empty());
        assert_eq!(world.branch_count(project, &item), Some(1), "o ramo fecha mesmo sem acordar ninguém");
    }

    #[tokio::test]
    async fn avisos_adiados_do_mesmo_lider_chegam_todos_e_em_ordem() {
        let world = world();
        let project = world.project();
        let first = world.card(project, "In progress");
        let second = world.card(project, "In progress");
        let argo = Agent::argo();
        world.open_branches(project, &first, 1);
        world.open_branches(project, &second, 1);
        world.hold_leader_waiting(project, &argo);
        world.mark_busy(project, &argo);
        for (item, result) in [(&first, "lote A pronto"), (&second, "lote B pronto")] {
            let key = SessionKey { project_id: project, agent: Agent::lumen() };
            let mut outcome = branch(item, Some(&argo));
            outcome.parallel_result = Some(result.to_string());
            release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;
        }
        assert!(world.queue_after_settle(project, &argo).await.is_empty(), "líder ocupado: nada sai ainda");

        batch::flush_deferred_wake(world.app.handle(), &world.state(), project, &argo);

        let queued = wait_queue_len(&world, project, &argo, 2).await;
        assert_eq!(queued.len(), 2, "{queued:?}");
        assert!(queued[0].contains("lote A pronto") && queued[1].contains("lote B pronto"), "{queued:?}");
    }

    #[tokio::test]
    async fn decisao_aberta_adia_o_aviso_e_ele_chega_quando_a_decisao_sai() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let argo = Agent::argo();
        world.open_branches(project, &item, 1);
        world.hold_leader_waiting(project, &argo);
        world.open_decision_for(project, &argo, None);
        let key = SessionKey { project_id: project, agent: Agent::lumen() };
        let mut outcome = branch(&item, Some(&argo));
        outcome.parallel_result = Some("feito".to_string());

        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;
        assert!(world.queue_after_settle(project, &argo).await.is_empty());

        dismiss_decision(world.app.handle(), &world.state(), 500).expect("decisão dispensada");

        let queued = world.wait_wake(project, &argo).await;
        assert_eq!(queued.len(), 1, "{queued:?}");
        assert!(queued[0].contains("feito"), "{}", queued[0]);
    }

    #[tokio::test]
    async fn pedido_de_agente_para_agente_pausado_espera_a_despausa() {
        let world = world();
        let project = world.project();
        let lumen = Agent::lumen();
        world.db().set_agent_paused(project, lumen.clone(), true).expect("lumen pausada");
        let mut context = RequestContext::new(None, None, None);
        context.silent = true;

        let outcome = handle_request_from(
            world.app.handle(),
            &world.state(),
            "revise o login",
            Speaker::from(Agent::argo()),
            lumen.clone(),
            project,
            context,
        )
        .await
        .expect("pedido aceito");

        assert_eq!(outcome, RequestOutcome::Queued);
        assert_eq!(world.state().flow.lock().unwrap().held_requests.len(), 1);
        world.hold_leader_waiting(project, &lumen);

        crate::commands::team::set_agent_paused_exec(
            world.app.handle(),
            crate::commands::team::SetAgentPausedArgs { project_id: project, agent: lumen.clone(), paused: false },
        )
        .expect("lumen despausada");

        assert_eq!(world.wait_wake(project, &lumen).await, ["revise o login"]);
        assert!(world.state().flow.lock().unwrap().held_requests.is_empty());
    }

    #[test]
    fn fila_so_junta_pedidos_do_mesmo_card_e_canal_sem_retorno_pendente() {
        let world = world();
        let project = world.project();
        let key = SessionKey { project_id: project, agent: Agent::argo() };
        let job = |text: &str, item: Option<&str>, run: u64| QueuedJob {
            db_id: None,
            text: text.to_string(),
            context: RequestContext::new(Some(run), item.map(str::to_string), None),
            queued_at: Instant::now(),
        };
        let mut answering = job("responda a Lumen", Some("A"), 5);
        answering.context.reply_to = Some(Agent::lumen());
        world.state().flow.lock().unwrap().pending.insert(
            key.clone(),
            VecDeque::from([
                job("primeiro de A", Some("A"), 1),
                job("segundo de A", Some("A"), 2),
                job("de B", Some("B"), 3),
                job("terceiro de A", Some("A"), 4),
                answering,
            ]),
        );
        let drain = || drain_next_jobs_with_db(None, &world.state(), key.clone()).expect("fila");

        let (combined, extra_runs) = combine_queued_jobs(Locale::PtBr, drain());
        assert_eq!(combined.context.item_id.as_deref(), Some("A"));
        assert!(combined.text.contains("primeiro de A") && combined.text.contains("segundo de A"), "{}", combined.text);
        assert!(!combined.text.contains("de B"), "{}", combined.text);
        assert_eq!(extra_runs, [2]);

        let texts = |jobs: Vec<QueuedJob>| jobs.into_iter().map(|job| job.text).collect::<Vec<_>>();
        assert_eq!(texts(drain()), ["de B"]);
        assert_eq!(texts(drain()), ["terceiro de A"], "pedido com retorno pendente não entra no mesmo turno");
        let last = drain();
        assert_eq!(last[0].context.reply_to, Some(Agent::lumen()), "reply_to do pedido segue com ele");
    }

    #[tokio::test]
    async fn esperas_avisos_e_pedidos_segurados_atravessam_o_reinicio() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let (argo, lumen) = (Agent::argo(), Agent::lumen());
        // Agentes pausados: na volta tudo fica segurado de novo, sem abrir a CLI.
        world.db().set_agent_paused(project, argo.clone(), true).expect("argo pausado");
        world.db().set_agent_paused(project, lumen.clone(), true).expect("lumen pausada");
        {
            let state = world.state();
            let mut flow = state.flow.lock().unwrap();
            flow.waiting.entry(project).or_default().push_back(WaitingDelegation {
                base: lumen.clone(),
                text: "etapa 2".to_string(),
                context: RequestContext::new(None, Some(item.clone()), None),
                reason: WaitingReason::Paused,
                queued_at: Instant::now(),
            });
            flow.defer_wake(project, argo.clone(), wake(&argo, &lumen, Some(&item), "ramo voltou"));
            flow.held_requests.push(HeldRequest {
                project_id: project,
                from: Speaker::from(argo.clone()),
                recipient: lumen.clone(),
                text: "revise".to_string(),
                context: RequestContext::new(None, None, None),
            });
        }

        // Sem encerramento limpo (queda, kill, atualização): só a gravação periódica leva as esperas ao banco.
        let mut last_saved = "{}".to_string();
        autosave_pending(world.app.handle(), &mut last_saved);
        let saved = world.db().load_settings().unwrap().get(crate::db::SETTING_PENDING_ORCHESTRATION).cloned().unwrap_or_default();
        assert!(saved.contains("etapa 2") && saved.contains("revise") && saved.contains("ramo voltou"), "{saved}");
        {
            let state = world.state();
            let flow = state.flow.lock().unwrap();
            assert_eq!(flow.held_requests.len(), 1, "a gravação periódica não tira nada da memória");
        }

        save_pending(world.app.handle(), &world.state()).expect("snapshot gravado");
        {
            let state = world.state();
            let flow = state.flow.lock().unwrap();
            assert!(flow.waiting.is_empty() && flow.deferred_wakes.is_empty() && flow.held_requests.is_empty());
        }

        restore_pending(world.app.handle()).expect("snapshot restaurado");
        tokio::time::sleep(WAKE_SETTLE).await;

        let state = world.state();
        let flow = state.flow.lock().unwrap();
        assert_eq!(flow.waiting.get(&project).map(VecDeque::len), Some(1));
        assert_eq!(flow.deferred_wakes.get(&(project, argo.clone())).map(Vec::len), Some(1));
        assert_eq!(flow.held_requests.len(), 1);
        assert_eq!(flow.held_requests[0].text, "revise");
        drop(flow);
        assert_eq!(
            world.db().load_settings().unwrap().get(crate::db::SETTING_PENDING_ORCHESTRATION).map(String::as_str),
            Some("{}"),
            "o snapshot é consumido na abertura"
        );
    }

    #[tokio::test]
    async fn aviso_mais_recente_do_mesmo_agente_no_mesmo_card_substitui_o_anterior() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let (argo, lumen) = (Agent::argo(), Agent::lumen());
        world.hold_leader_waiting(project, &argo);
        world.mark_busy(project, &argo);
        for result in ["lote 1 antigo", "lote 2 e 3 atual"] {
            world.open_branches(project, &item, 1);
            let key = SessionKey { project_id: project, agent: lumen.clone() };
            let mut outcome = branch(&item, Some(&argo));
            outcome.parallel_result = Some(result.to_string());
            release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;
        }

        batch::flush_deferred_wake(world.app.handle(), &world.state(), project, &argo);

        let queued = world.wait_wake(project, &argo).await;
        assert_eq!(queued.len(), 1, "aviso antigo do mesmo agente no mesmo card deve ser substituído: {queued:?}");
        assert!(queued[0].contains("lote 2 e 3 atual"), "{}", queued[0]);
    }

    #[tokio::test]
    async fn retorno_sem_texto_direto_busca_ultima_fala_do_proprio_agente() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let (argo, lumen) = (Agent::argo(), Agent::lumen());
        world.db().insert_message(project, Speaker::from(lumen.clone()), Speaker::User, "Lote 2 entregue com testes.", 1000, None, Some(&item), None, None, None).unwrap();
        world.db().insert_message(project, Speaker::from(argo.clone()), Speaker::User, "Aguardando retorno.", 2000, None, Some(&item), None, None, None).unwrap();
        world.open_branches(project, &item, 1);
        world.hold_leader_waiting(project, &argo);
        world.mark_busy(project, &argo);

        let key = SessionKey { project_id: project, agent: lumen };
        let mut outcome = branch(&item, Some(&argo));
        outcome.parallel = true;
        outcome.awaits_return = false;
        outcome.parallel_result = None;
        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        batch::flush_deferred_wake(world.app.handle(), &world.state(), project, &argo);

        let queued = world.wait_wake(project, &argo).await;
        assert_eq!(queued.len(), 1, "{queued:?}");
        assert!(queued[0].contains("Lote 2 entregue com testes."), "deve trazer a última fala do próprio agente: {}", queued[0]);
    }

    #[tokio::test]
    async fn in_review_descarta_avisos_obsoletos_e_preserva_pedido_do_usuario() {
        let world = world();
        let project = world.project();
        let item = world.card(project, "In progress");
        let (argo, vigil) = (Agent::argo(), Agent::lumen());
        world.hold_leader_waiting(project, &argo);
        world.mark_busy(project, &argo);
        {
            let state = world.state();
            let mut flow = state.flow.lock().unwrap();
            flow.defer_wake(project, argo.clone(), wake(&argo, &vigil, Some(&item), "lote 5 antigo"));
            let mut silent_ctx = RequestContext::new(None, Some(item.clone()), None);
            silent_ctx.silent = true;
            silent_ctx.user_authored = false;
            let mut user_ctx = RequestContext::new(None, Some(item.clone()), None);
            user_ctx.silent = false;
            user_ctx.user_authored = true;
            let key = SessionKey { project_id: project, agent: argo.clone() };
            let queue = flow.pending.entry(key).or_default();
            queue.push_back(QueuedJob::new(None, "A delegação para Vigil foi interrompida.".to_string(), silent_ctx));
            queue.push_back(QueuedJob::new(None, "Crie o card T3 ao finalizar.".to_string(), user_ctx));
        }

        world.db().advance_card(project, &item, "In review").unwrap();
        clear_obsolete_card_wakes(world.app.handle(), &world.state(), project, &item);

        // Novo aviso de delegação em card já em In review também é descartado pelo wake_gate.
        world.open_branches(project, &item, 1);
        let key = SessionKey { project_id: project, agent: vigil };
        let mut outcome = branch(&item, Some(&argo));
        outcome.parallel_result = Some("retorno tardio".to_string());
        release_branch(world.app.handle(), &world.state(), &world.team(), &key, outcome).await;

        let state = world.state();
        let flow = state.flow.lock().unwrap();
        assert!(flow.deferred_wakes.is_empty(), "avisos adiados do card em revisão devem sair");
        let argo_key = SessionKey { project_id: project, agent: argo };
        let remaining: Vec<&str> = flow
            .pending
            .get(&argo_key)
            .into_iter()
            .flatten()
            .map(|job| job.text.as_str())
            .collect();
        assert_eq!(remaining, ["Crie o card T3 ao finalizar."]);
    }
}
