use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use tauri::{Listener, Manager};

use super::*;
use super::super::emit::emit_state;
use crate::agents::Agent;
use crate::session_key::SessionKey;
use crate::events::{AgentState, EVENT_NAME};
use crate::mcp::support::build_app;
use crate::state::{
    ActiveDelegation, AppState, QueuedJob, RequestContext, MAX_WATCHDOG_RETRIES,
};

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

const PROJECT: i64 = 1;
const OTHER_PROJECT: i64 = 2;
const PING: Duration = Duration::from_secs(20);
const ITEM: &str = "card-7";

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
    let dir = std::env::temp_dir().join(format!(
        "vokia-watchdog-test-{}-{}",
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

fn key(project_id: i64, agent: &Agent) -> (i64, Agent, Option<String>) {
    (project_id, agent.clone(), Some(ITEM.to_string()))
}

fn delegation(project_id: i64, agent: &Agent, age: Duration) -> ActiveDelegation {
    ActiveDelegation {
        project_id,
        to_agent: agent.clone(),
        item_id: Some(ITEM.to_string()),
        created_at: Instant::now().checked_sub(age).expect("relógio monotônico com mais de 1 minuto"),
        ping_interval: PING,
        activated: false,
        retries: 0,
        batch: None,
    }
}

impl World {
    fn state(&self) -> tauri::State<'_, AppState> {
        self.app.state::<AppState>()
    }

    fn register(&self, delegation: ActiveDelegation) {
        let key = (delegation.project_id, delegation.to_agent.clone(), delegation.item_id.clone());
        self.state().flow.lock().unwrap().active_delegations.insert(key, delegation);
    }

    fn snapshot(&self, project_id: i64, agent: &Agent) -> Option<(bool, u32, Duration)> {
        let state = self.state();
        let flow = state.flow.lock().unwrap();
        flow.active_delegations
            .get(&key(project_id, agent))
            .map(|entry| (entry.activated, entry.retries, entry.created_at.elapsed()))
    }

    fn expire(&self, project_id: i64, agent: &Agent) {
        let state = self.state();
        let mut flow = state.flow.lock().unwrap();
        let entry = flow.active_delegations.get_mut(&key(project_id, agent)).expect("delegação registrada");
        entry.created_at = Instant::now().checked_sub(PING + Duration::from_secs(1)).unwrap();
    }

    fn errors(&self) -> Vec<String> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|event| event["type"] == "error")
            .map(|event| event["message"].as_str().unwrap().to_string())
            .collect()
    }

    fn sweep(&self) {
        sweep_silent_delegations(self.app.handle());
    }
}

#[test]
fn estado_sending_ou_thinking_do_agente_destino_marca_a_delegacao_como_ativada() {
    for state in [AgentState::Sending, AgentState::Thinking] {
        let world = world();
        let Lumen = Agent::lumen();
        world.register(delegation(PROJECT, &Lumen, Duration::ZERO));

        emit_state(world.app.handle(), PROJECT, Lumen.clone(), state, Some(ITEM)).unwrap();

        assert_eq!(world.snapshot(PROJECT, &Lumen).map(|(activated, _, _)| activated), Some(true));
    }
}

#[test]
fn estado_idle_ou_waiting_nao_ativa_a_delegacao() {
    for state in [AgentState::Idle, AgentState::Waiting] {
        let world = world();
        let Lumen = Agent::lumen();
        world.register(delegation(PROJECT, &Lumen, Duration::ZERO));

        emit_state(world.app.handle(), PROJECT, Lumen.clone(), state, Some(ITEM)).unwrap();

        assert_eq!(world.snapshot(PROJECT, &Lumen).map(|(activated, _, _)| activated), Some(false));
    }
}

#[test]
fn ativacao_vale_so_para_o_agente_e_o_projeto_do_estado_emitido() {
    let world = world();
    let Lumen = Agent::lumen();
    let Argo = Agent::argo();
    world.register(delegation(PROJECT, &Lumen, Duration::ZERO));
    world.register(delegation(PROJECT, &Argo, Duration::ZERO));
    world.register(delegation(OTHER_PROJECT, &Lumen, Duration::ZERO));

    emit_state(world.app.handle(), PROJECT, Lumen.clone(), AgentState::Thinking, Some(ITEM)).unwrap();

    assert_eq!(world.snapshot(PROJECT, &Lumen).unwrap().0, true);
    assert_eq!(world.snapshot(PROJECT, &Argo).unwrap().0, false);
    assert_eq!(world.snapshot(OTHER_PROJECT, &Lumen).unwrap().0, false);
}

#[test]
fn varredura_remove_delegacao_ativada_sem_tentar_de_novo_nem_avisar_erro() {
    let world = world();
    let Lumen = Agent::lumen();
    let mut active = delegation(PROJECT, &Lumen, PING + Duration::from_secs(1));
    active.activated = true;
    world.register(active);

    world.sweep();

    assert!(world.snapshot(PROJECT, &Lumen).is_none());
    assert!(world.errors().is_empty());
}

#[test]
fn varredura_nao_mexe_em_delegacao_silenciosa_antes_do_intervalo() {
    let world = world();
    let Lumen = Agent::lumen();
    world.register(delegation(PROJECT, &Lumen, Duration::from_secs(5)));

    world.sweep();

    let (activated, retries, _) = world.snapshot(PROJECT, &Lumen).expect("continua registrada");
    assert!(!activated);
    assert_eq!(retries, 0);
    assert!(world.errors().is_empty());
}

#[test]
fn varredura_conta_tentativa_reinicia_o_relogio_e_so_desiste_depois_do_limite() {
    let world = world();
    let Lumen = Agent::lumen();
    world.register(delegation(PROJECT, &Lumen, PING + Duration::from_secs(1)));

    for attempt in 1..=MAX_WATCHDOG_RETRIES {
        world.sweep();
        let (_, retries, elapsed) = world.snapshot(PROJECT, &Lumen).expect("ainda tentando");
        assert_eq!(retries, attempt);
        assert!(elapsed < PING, "o relógio recomeça a cada tentativa");
        assert!(world.errors().is_empty(), "nada de erro na tentativa {attempt}");
        world.expire(PROJECT, &Lumen);
    }

    world.sweep();

    assert!(world.snapshot(PROJECT, &Lumen).is_none());
    assert_eq!(
        world.errors(),
        [format!("O agente {} não respondeu à delegação do card {ITEM}.", Lumen.as_str())]
    );
}

#[test]
fn delegacao_ativada_entre_tentativas_nao_gera_erro() {
    let world = world();
    let Lumen = Agent::lumen();
    world.register(delegation(PROJECT, &Lumen, PING + Duration::from_secs(1)));
    world.sweep();
    world.expire(PROJECT, &Lumen);

    emit_state(world.app.handle(), PROJECT, Lumen.clone(), AgentState::Sending, Some(ITEM)).unwrap();
    world.sweep();
    world.sweep();

    assert!(world.snapshot(PROJECT, &Lumen).is_none());
    assert!(world.errors().is_empty());
}

#[test]
fn desistencia_sem_card_nao_cita_card_na_mensagem() {
    let world = world();
    let Lumen = Agent::lumen();
    let mut silent = delegation(PROJECT, &Lumen, PING + Duration::from_secs(1));
    silent.item_id = None;
    silent.retries = MAX_WATCHDOG_RETRIES;
    world.state().flow.lock().unwrap().active_delegations.insert((PROJECT, Lumen.clone(), None), silent);

    world.sweep();

    assert_eq!(world.errors(), [format!("O agente {} não respondeu à delegação.", Lumen.as_str())]);
}

fn dispatched_ping(ping_seconds: Option<u64>) -> Duration {
    let world = world();
    let Lumen = Agent::lumen();
    let mut context = RequestContext::new(None, None, None);
    context.ping_seconds = ping_seconds;

    start_dispatch(world.app.handle(), &world.state(), PROJECT, &Lumen, "Revise", context, 1, 1, false).unwrap();

    let state = world.state();
    let flow = state.flow.lock().unwrap();
    let ping = flow.active_delegations.get(&(PROJECT, Lumen, None)).expect("delegação registrada no despacho").ping_interval;
    ping
}

#[test]
fn despacho_registra_ping_padrao_de_20s_e_limita_o_pedido_entre_5_e_300s() {
    assert_eq!(dispatched_ping(None), Duration::from_secs(20));
    assert_eq!(dispatched_ping(Some(0)), Duration::from_secs(5));
    assert_eq!(dispatched_ping(Some(1)), Duration::from_secs(5));
    assert_eq!(dispatched_ping(Some(5)), Duration::from_secs(5));
    assert_eq!(dispatched_ping(Some(45)), Duration::from_secs(45));
    assert_eq!(dispatched_ping(Some(300)), Duration::from_secs(300));
    assert_eq!(dispatched_ping(Some(9999)), Duration::from_secs(300));
}

const OTHER_ITEM: &str = "card-9";

fn registered_keys(world: &World) -> Vec<(i64, String, Option<String>)> {
    let state = world.state();
    let flow = state.flow.lock().unwrap();
    let mut keys: Vec<_> = flow
        .active_delegations
        .keys()
        .map(|(project_id, agent, item)| (*project_id, agent.as_str().to_string(), item.clone()))
        .collect();
    keys.sort();
    keys
}

fn reserve_session(world: &World, agent: &Agent) -> SessionKey {
    let key = SessionKey { project_id: PROJECT, agent: agent.clone() };
    let state = world.state();
    let mut flow = state.flow.lock().unwrap();
    flow.pending.insert(key.clone(), VecDeque::new());
    flow.running.insert(key.clone(), "run".to_string());
    key
}

fn register_with_item(world: &World, project_id: i64, agent: &Agent, item: Option<&str>) {
    let mut entry = delegation(project_id, agent, Duration::ZERO);
    entry.item_id = item.map(str::to_string);
    world
        .state()
        .flow
        .lock()
        .unwrap()
        .active_delegations
        .insert((project_id, agent.clone(), entry.item_id.clone()), entry);
}

#[test]
fn abandonar_o_fluxo_antes_de_sending_remove_so_a_delegacao_daquele_card() {
    let world = world();
    let Lumen = Agent::lumen();
    let Argo = Agent::argo();
    register_with_item(&world, PROJECT, &Lumen, Some(ITEM));
    register_with_item(&world, PROJECT, &Lumen, Some(OTHER_ITEM));
    register_with_item(&world, PROJECT, &Argo, Some(ITEM));
    register_with_item(&world, OTHER_PROJECT, &Lumen, Some(ITEM));
    let key = reserve_session(&world, &Lumen);

    abandon_flow(world.app.handle(), &world.state(), &key, Some(ITEM));

    assert_eq!(
        registered_keys(&world),
        [
            (PROJECT, Argo.as_str().to_string(), Some(ITEM.to_string())),
            (PROJECT, Lumen.as_str().to_string(), Some(OTHER_ITEM.to_string())),
            (OTHER_PROJECT, Lumen.as_str().to_string(), Some(ITEM.to_string())),
        ]
    );
    let state = world.state();
    let flow = state.flow.lock().unwrap();
    assert!(!flow.pending.contains_key(&key));
    assert!(!flow.running.contains_key(&key));
}

#[test]
fn abandonar_fluxo_sem_card_remove_a_delegacao_sem_card() {
    let world = world();
    let Lumen = Agent::lumen();
    register_with_item(&world, PROJECT, &Lumen, None);
    register_with_item(&world, PROJECT, &Lumen, Some(ITEM));
    let key = reserve_session(&world, &Lumen);

    abandon_flow(world.app.handle(), &world.state(), &key, None);

    assert_eq!(registered_keys(&world), [(PROJECT, Lumen.as_str().to_string(), Some(ITEM.to_string()))]);
}

#[test]
fn fim_do_fluxo_sem_jobs_na_fila_limpa_as_delegacoes_do_agente_e_do_projeto() {
    let world = world();
    let Lumen = Agent::lumen();
    let Argo = Agent::argo();
    register_with_item(&world, PROJECT, &Lumen, Some(ITEM));
    register_with_item(&world, PROJECT, &Lumen, None);
    register_with_item(&world, PROJECT, &Argo, Some(ITEM));
    register_with_item(&world, OTHER_PROJECT, &Lumen, Some(ITEM));
    let key = reserve_session(&world, &Lumen);

    let next = next_job(&world.state(), key.clone()).unwrap();

    assert!(next.is_none());
    assert_eq!(
        registered_keys(&world),
        [
            (PROJECT, Argo.as_str().to_string(), Some(ITEM.to_string())),
            (OTHER_PROJECT, Lumen.as_str().to_string(), Some(ITEM.to_string())),
        ]
    );
    let state = world.state();
    let flow = state.flow.lock().unwrap();
    assert!(!flow.pending.contains_key(&key));
    assert!(!flow.running.contains_key(&key));
}

#[test]
fn fluxo_com_job_na_fila_continua_e_mantem_as_delegacoes_registradas() {
    let world = world();
    let Lumen = Agent::lumen();
    register_with_item(&world, PROJECT, &Lumen, Some(ITEM));
    let key = reserve_session(&world, &Lumen);
    world.state().flow.lock().unwrap().pending.get_mut(&key).unwrap().push_back(QueuedJob {
        db_id: None,
        text: "próximo".to_string(),
        context: RequestContext::new(None, Some(ITEM.to_string()), None),
        queued_at: std::time::Instant::now(),
    });

    let next = next_job(&world.state(), key).unwrap();

    assert_eq!(next.map(|job| job.text), Some("próximo".to_string()));
    assert_eq!(registered_keys(&world), [(PROJECT, Lumen.as_str().to_string(), Some(ITEM.to_string()))]);
}

#[test]
fn emit_state_propaga_item_id_apenas_quando_presente() {
    let world = world();
    let Lumen = Agent::lumen();

    emit_state(world.app.handle(), PROJECT, Lumen.clone(), AgentState::Thinking, Some(ITEM)).unwrap();
    emit_state(world.app.handle(), PROJECT, Lumen, AgentState::Idle, None).unwrap();

    let states: Vec<Value> = world
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|event| event["type"] == "agent-state")
        .cloned()
        .collect();
    assert_eq!(states.len(), 2);
    assert_eq!(states[0]["state"], "thinking");
    assert_eq!(states[0]["itemId"], ITEM);
    assert_eq!(states[1]["state"], "idle");
    assert!(states[1].get("itemId").is_none());
}

#[test]
fn emit_message_e_emit_error_message_preservam_item_id_do_escopo() {
    let world = world();
    let db_state = world.app.state::<crate::db::DbState>();
    let db = db_state.require().unwrap();
    let project_id = db
        .insert_project(&crate::db::NewProject {
            name: "p1",
            symbol: "folder",
            description: "",
            path: &world.dir.to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .unwrap()
        .id;
    let speaker = crate::events::Speaker::from(Agent::lumen());
    let scope = crate::orchestrator::MessageScope {
        channel_id: None,
        item_id: Some(ITEM),
    };

    crate::orchestrator::emit_message(
        world.app.handle(),
        project_id,
        speaker.clone(),
        crate::events::Speaker::User,
        "progresso",
        scope,
        None,
        None,
        None,
    )
    .unwrap();
    crate::orchestrator::emit::emit_error_message(
        world.app.handle(),
        project_id,
        speaker,
        scope,
        "falha",
    )
    .unwrap();

    let messages: Vec<Value> = world
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|event| event["type"] == "message")
        .cloned()
        .collect();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["itemId"], ITEM);
    assert_eq!(messages[0]["text"], "progresso");
    assert_eq!(messages[1]["itemId"], ITEM);
    assert_eq!(messages[1]["text"], "falha");
    assert_eq!(messages[1]["isError"], true);
}

fn run_item(world: &World, project_id: i64, agent: &Agent, item: &str) {
    let key = SessionKey { project_id, agent: agent.clone() };
    let state = world.state();
    let mut flow = state.flow.lock().unwrap();
    flow.pending.insert(key.clone(), VecDeque::new());
    flow.running.insert(key, item.to_string());
}

fn moving(world: &World, agent: &Agent) -> bool {
    stage_is_moving(&world.state(), PROJECT, ITEM, agent)
}

#[test]
fn etapa_parada_nao_espera_outra_task_do_projeto_terminar() {
    let world = world();
    run_item(&world, PROJECT, &Agent::argo(), OTHER_ITEM);

    assert!(!moving(&world, &Agent::lumen()));
}

#[test]
fn etapa_com_o_proprio_card_rodando_esta_andando() {
    let world = world();
    run_item(&world, PROJECT, &Agent::argo(), ITEM);

    assert!(moving(&world, &Agent::lumen()));
}

#[test]
fn etapa_cujo_agente_ou_replica_esta_ocupado_no_projeto_esta_andando() {
    let world = world();
    let Lumen = Agent::lumen();
    run_item(&world, PROJECT, &crate::agents::replica_id(&Lumen, 2), OTHER_ITEM);

    assert!(moving(&world, &Lumen));
}

#[test]
fn etapa_com_delegacao_pendente_para_o_card_esta_andando() {
    let world = world();
    register_with_item(&world, PROJECT, &Agent::argo(), Some(ITEM));

    assert!(moving(&world, &Agent::lumen()));
}

#[test]
fn mesmo_card_rodando_em_outro_projeto_nao_conta() {
    let world = world();
    let Lumen = Agent::lumen();
    run_item(&world, OTHER_PROJECT, &Lumen, ITEM);

    assert!(!moving(&world, &Lumen));
}

#[test]
fn etapa_gravada_com_replica_ve_o_agente_base_ocupado() {
    let world = world();
    let Lumen = Agent::lumen();
    run_item(&world, PROJECT, &Lumen, OTHER_ITEM);

    assert!(moving(&world, &crate::agents::replica_id(&Lumen, 2)));
}

#[test]
fn desistencia_com_card_fica_registrada_na_atividade_do_card() {
    let world = world();
    let db_state = world.app.state::<crate::db::DbState>();
    let db = db_state.require().unwrap();
    let project_id = db
        .insert_project(&crate::db::NewProject {
            name: "p1",
            symbol: "folder",
            description: "",
            path: &world.dir.to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .unwrap()
        .id;
    let card = db
        .create_card(
            project_id,
            &crate::db::NewCard {
                title: "Card travado".to_string(),
                description: None,
                origin: "usuario".to_string(),
                links: Vec::new(),
            },
        )
        .unwrap();
    let Lumen = Agent::lumen();
    let mut silent = delegation(project_id, &Lumen, PING + Duration::from_secs(1));
    silent.item_id = Some(card.id.clone());
    silent.retries = MAX_WATCHDOG_RETRIES;
    world
        .state()
        .flow
        .lock()
        .unwrap()
        .active_delegations
        .insert((project_id, Lumen.clone(), Some(card.id.clone())), silent);

    world.sweep();

    let activity = db.read_card(project_id, &card.id).unwrap().activity;
    let expected = format!("O agente {} não respondeu à delegação do card {}.", Lumen.as_str(), card.id);
    assert_eq!(activity.last().map(|entry| entry.text.as_str()), Some(expected.as_str()));
}

// O watchdog reenvia etapa travada gastando uma tentativa; parada do usuário não é trava e não pode consumir tentativas.
#[test]
fn etapa_parada_pelo_usuario_nao_conta_como_travada() {
    let world = world();
    let db_state = world.app.state::<crate::db::DbState>();
    let db = db_state.db().expect("banco aberto");
    let project = db
        .insert_project(&crate::db::NewProject {
            name: "parada",
            symbol: "folder",
            description: "",
            path: &world.dir.to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto")
        .id;
    let card = db
        .create_card(
            project,
            &crate::db::NewCard {
                title: "Card".to_string(),
                description: None,
                origin: "usuario".to_string(),
                links: Vec::new(),
            },
        )
        .expect("card")
        .id;
    let Lumen = Agent::lumen();
    let held = || super::watchdog::held_by_user(world.app.handle(), db, project, &Lumen, &card);

    db.advance_card(project, &card, "In progress").expect("em execução");
    db.sync_task_executions(project, 1).expect("execução aberta");
    assert!(!held(), "card em execução sem pausa está de fato travado");

    db.set_agent_paused(project, Lumen.clone(), true).expect("agente pausado");
    assert!(held(), "agente pausado pelo usuário");
    db.set_agent_paused(project, Lumen.clone(), false).expect("agente despausado");

    db.set_execution_pause(project, &card, true).expect("task pausada");
    assert!(held(), "task pausada pelo usuário");
    db.set_execution_pause(project, &card, false).expect("task retomada");

    db.move_backlog_item(project, &card, "Ready").expect("card parado");
    assert!(held(), "card parado pelo usuário voltou para Ready");
}

