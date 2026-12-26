use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, World};
use super::command_confirmation_tests::{setup, Sandbox};
use crate::agents::Agent;
use crate::events::{DecisionKind, DecisionQuestion};
use crate::i18n::{locale_from_app, text};
use crate::orchestrator::plan_approval::{PLAN_ADJUST, PLAN_APPROVE};
use crate::permissions::ExecutionMode;
use crate::state::{AppState, PendingDecision};

const ROUND_TITLE: &str = "Escopo do bot";
const DECISION_ID: u64 = 41;

// Falhas que o teste cobre: rodada malformada aceita (multi sem opções, recomendada fora das opções,
// perguntas fora de kind pergunta); campos multi/recommended perdidos no caminho; respostas da rodada
// chegando ao agente separadas, sem o texto livre ou aceitas com opção que não existe; resposta inválida
// fechando a rodada; aprovar o plano sem sair do planejamento ou sem acordar o agente para executar;
// ajuste sem motivo; agente fora do planejamento recebendo a instrução de entrevista.

fn round_args() -> Value {
    json!({
        "kind": "pergunta",
        "title": ROUND_TITLE,
        "questions": [
            { "title": "Qual plataforma?", "options": ["Discord", "Telegram"], "recommended": "Discord" },
            { "title": "Quais módulos?", "options": ["Combate", "Inventário", "Loja"], "multi": true },
            { "title": "Algum prazo?" }
        ]
    })
}

fn open_round(world: &World, project_id: i64, questions: Vec<DecisionQuestion>) {
    open(world, project_id, DecisionKind::Pergunta, ROUND_TITLE, Vec::new(), questions);
}

fn open(
    world: &World,
    project_id: i64,
    kind: DecisionKind,
    title: &str,
    options: Vec<String>,
    questions: Vec<DecisionQuestion>,
) {
    world.app.state::<AppState>().decisions.lock().unwrap().insert(
        DECISION_ID,
        PendingDecision {
            agent: Agent::ember(),
            project_id,
            kind,
            title: title.to_string(),
            detail: String::new(),
            request: String::new(),
            item_id: None,
            options,
            questions,
            channel_id: None,
            room_id: None,
        },
    );
}

fn answer(world: &World, answer: &str) -> Result<(), String> {
    let app = world.app.handle().clone();
    let answer = answer.to_string();
    tauri::async_runtime::block_on(async move {
        let state = app.state::<AppState>();
        crate::orchestrator::answer_decision(&app, &state, DECISION_ID, &answer).await
    })
    .map_err(|error| error.to_string())
}

fn still_open(world: &World) -> bool {
    world.app.state::<AppState>().decisions.lock().unwrap().contains_key(&DECISION_ID)
}

fn mode(world: &World, project_id: i64) -> ExecutionMode {
    world.app.state::<AppState>().permissions.mode(world.app.handle(), &crate::permissions::ExecutionOrigin::project(project_id))
}

fn enter_planning(world: &World, project_id: i64) {
    world
        .app
        .state::<AppState>()
        .permissions
        .set_mode(world.app.handle(), crate::permissions::ExecutionOrigin::project(project_id), ExecutionMode::Planning)
        .expect("modo planejamento");
}

// O prompt chega à CLI como JSON: o trecho comparado para antes das aspas, que viriam escapadas.
fn interview_note(world: &World) -> &'static str {
    let note = text(locale_from_app(world.app.handle()), "prompts.planningInterview");
    note.split('"').next().unwrap_or(note)
}

#[test]
fn rodada_publicada_pelo_schema_guarda_todas_as_perguntas_com_multi_e_recomendada() {
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);

    let outcome = world.call(&ember, "request_decision", round_args());

    assert!(!outcome.is_error, "{}", outcome.text);
    let decision = ember.slot.lock().decision.clone().expect("rodada registrada");
    assert_eq!(decision.kind, DecisionKind::Pergunta);
    assert_eq!(decision.questions.len(), 3);
    assert_eq!(decision.questions[0].recommended.as_deref(), Some("Discord"));
    assert!(decision.questions[1].multi);
    assert!(decision.questions[2].options.is_empty(), "pergunta aberta aceita só texto");
}

#[test]
fn rodada_malformada_e_recusada_com_o_motivo() {
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);
    let malformed = [
        json!({ "kind": "escolha", "title": "x", "options": ["a"], "questions": [{ "title": "q" }] }),
        json!({ "kind": "pergunta", "title": "x", "questions": [{ "title": "q", "options": ["a"], "multi": true }] }),
        json!({ "kind": "pergunta", "title": "x", "questions": [{ "title": "q", "options": ["a", "b"], "recommended": "c" }] }),
        json!({ "kind": "pergunta", "title": "x", "questions": [{ "title": "  " }] }),
    ];

    for arguments in malformed {
        let outcome = world.call(&ember, "request_decision", arguments.clone());
        assert!(outcome.is_error, "deveria recusar {arguments}: {}", outcome.text);
        assert!(ember.slot.lock().decision.is_none(), "nada fica registrado: {arguments}");
    }
}

#[test]
fn respostas_da_rodada_chegam_juntas_ao_agente_com_o_texto_livre() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    world.call(&ember, "request_decision", round_args());
    let questions = ember.slot.lock().decision.clone().expect("rodada").questions;
    open_round(&world, project, questions);

    let answers = json!([
        { "selected": ["Discord"], "text": "" },
        { "selected": ["Combate", "Loja"], "text": "crafting também" },
        { "selected": [], "text": "" }
    ]);
    answer(&world, &answers.to_string()).expect("responder a rodada");

    assert!(!still_open(&world));
    let received = sandbox.received();
    for expected in [ROUND_TITLE, "Qual plataforma?", "Discord", "Combate, Loja", "crafting também", "Algum prazo?"] {
        assert!(received.contains(expected), "faltou {expected:?} no que o agente recebeu: {received}");
    }
}

#[test]
fn resposta_invalida_mantem_a_rodada_aberta_e_nao_acorda_o_agente() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    world.call(&ember, "request_decision", round_args());
    let questions = ember.slot.lock().decision.clone().expect("rodada").questions;
    open_round(&world, project, questions);
    let invalid = [
        json!([{ "selected": ["Slack"] }, { "selected": [] }, { "selected": [] }]),
        json!([{ "selected": ["Discord", "Telegram"] }, { "selected": [] }, { "selected": [] }]),
        json!([{ "selected": ["Discord"] }]),
    ];

    for answers in invalid {
        assert!(answer(&world, &answers.to_string()).is_err(), "deveria recusar {answers}");
        assert!(still_open(&world), "a rodada continua esperando o usuário: {answers}");
    }
    assert!(answer(&world, "Discord").is_err(), "texto solto não responde uma rodada");
    assert!(sandbox.received().is_empty(), "o agente não pode ser acordado por resposta inválida");
}

#[test]
fn aprovar_o_plano_volta_ao_modo_anterior_e_o_agente_executa() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, _) = setup(&world, &sandbox);
    enter_planning(&world, project);
    open(&world, project, DecisionKind::Plano, "Plano do bot", Vec::new(), Vec::new());

    answer(&world, PLAN_APPROVE).expect("aprovar o plano");

    assert_eq!(mode(&world, project), ExecutionMode::Auto, "volta ao modo de antes do planejamento");
    let received = sandbox.received();
    assert!(
        received.contains("aprovou") || received.contains("approved"),
        "o agente deve ser acordado para executar: {received}"
    );
    assert!(!received.contains(interview_note(&world)), "fora do planejamento não há entrevista");
}

#[test]
fn ajustar_o_plano_exige_motivo_e_continua_planejando() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, _) = setup(&world, &sandbox);
    enter_planning(&world, project);
    open(&world, project, DecisionKind::Plano, "Plano do bot", Vec::new(), Vec::new());

    assert!(answer(&world, PLAN_ADJUST).is_err(), "ajuste sem motivo é recusado");
    assert!(still_open(&world));

    answer(&world, &format!("{PLAN_ADJUST}: separar a loja em outra fase")).expect("ajustar");

    assert_eq!(mode(&world, project), ExecutionMode::Planning);
    let received = sandbox.received();
    assert!(received.contains("separar a loja em outra fase"), "{received}");
    assert!(
        received.contains(interview_note(&world)),
        "ainda planejando, o agente recebe a instrução de entrevista: {received}"
    );
}

#[test]
fn plano_ignora_opcoes_do_agente_e_usa_as_do_app() {
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);

    let outcome = world.call(
        &ember,
        "request_decision",
        json!({ "kind": "plano", "title": "Plano do bot", "options": ["Sim", "Não"] }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    let decision = ember.slot.lock().decision.clone().expect("plano registrado");
    assert_eq!(decision.options, [PLAN_APPROVE, PLAN_ADJUST]);
}
