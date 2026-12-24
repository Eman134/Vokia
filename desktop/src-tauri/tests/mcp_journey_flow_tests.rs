// Falhas cobertas, todas vistas na jornada com o Claude real: a tool de exclusão apagava o card sem cartão; qualquer
// mensagem fechava a decisão aberta; a resposta chegava a outra instância sem o pedido; ajustar o plano iniciava o card;
// id de card apagado voltava com o histórico alheio; a tela regravava a coluna antiga e tirava o card da revisão; prioridade pedida só virava texto; id público recusado pelas tools.
use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use super::command_confirmation_tests::{setup, Sandbox};
use crate::agents::Agent;
use crate::events::DecisionKind;
use crate::orchestrator::command_consent::{COMMAND_CONFIRM_ALLOW, COMMAND_CONFIRM_DENY};
use crate::state::{AppState, PendingDecision, RequestContext};

const ORIGINAL_REQUEST: &str = "Pinte a fachada da loja com a cor que eu escolher";

fn card_exists(world: &World, project: i64, id: &str) -> bool {
    world.db().list_backlog(project).unwrap().items.iter().any(|item| item.id == id)
}

fn answer(world: &World, id: u64, text: &str) {
    let app = world.app.handle().clone();
    tauri::async_runtime::block_on(async {
        let state = app.state::<AppState>();
        crate::orchestrator::answer_decision(&app, &state, id, text).await
    })
    .expect("responder a decisão");
}

fn say(world: &World, project: i64, item_id: Option<&str>, text: &str) {
    let app = world.app.handle().clone();
    let context = RequestContext::new(None, item_id.map(str::to_string), None);
    tauri::async_runtime::block_on(async {
        let state = app.state::<AppState>();
        crate::orchestrator::handle_request(&app, &state, text, Agent::ember(), project, context).await
    })
    .expect("enviar a mensagem");
}

fn ask_color(world: &World, project: i64) -> u64 {
    let options = vec!["Azul".to_string(), "Verde".to_string()];
    let id = world
        .db()
        .insert_decision(&crate::db::NewDecision {
            project_id: project,
            item_id: None,
            agent: Agent::ember().as_str(),
            kind: "escolha",
            title: "Qual cor?",
            detail: "",
            options: &options,
            questions: &[],
            request: ORIGINAL_REQUEST,
            channel_id: None,
            created_at: 1,
        })
        .expect("decisão gravada") as u64;
    let pending = PendingDecision {
        agent: Agent::ember(),
        project_id: project,
        kind: DecisionKind::Escolha,
        title: "Qual cor?".to_string(),
        detail: String::new(),
        request: ORIGINAL_REQUEST.to_string(),
        item_id: None,
        options,
        questions: Vec::new(),
        channel_id: None,
        room_id: None,
    };
    world.app.state::<AppState>().decisions.lock().unwrap().insert(id, pending);
    id
}

fn is_open(world: &World, id: u64) -> bool {
    world.app.state::<AppState>().decisions.lock().unwrap().contains_key(&id)
}

fn request_deletion(world: &World, who: &Caller, cited: &str) -> u64 {
    let outcome = world.call(who, "backlog_delete_item", json!({ "item_id": cited }));
    assert!(!outcome.is_error, "{}", outcome.text);
    let reply: Value = serde_json::from_str(&outcome.text).expect("JSON de confirmação pendente");
    assert_eq!(reply["status"], "awaiting_user_confirmation", "{reply}");
    reply["decisionId"].as_u64().expect("decisionId")
}

#[test]
fn excluir_card_pela_tool_espera_o_usuario_e_so_apaga_depois_de_confirmado() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    let card = world.create(&ember, "Card a excluir");

    let denied = request_deletion(&world, &ember, &card);
    assert!(card_exists(&world, project, &card), "nada é apagado antes da resposta");
    answer(&world, denied, COMMAND_CONFIRM_DENY);
    assert!(card_exists(&world, project, &card), "recusar mantém o card");

    let allowed = request_deletion(&world, &ember, &card);
    answer(&world, allowed, COMMAND_CONFIRM_ALLOW);
    assert!(!card_exists(&world, project, &card), "confirmar apaga");

    let missing = world.call(&ember, "backlog_delete_item", json!({ "item_id": card }));
    assert!(missing.is_error, "card inexistente não abre cartão: {}", missing.text);
}

#[test]
fn mensagem_sobre_outro_assunto_nao_responde_a_decisao_aberta() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, _) = setup(&world, &sandbox);
    let id = ask_color(&world, project);

    say(&world, project, None, "Anota uma tarefa para pintar a parede dos fundos de azul no mês que vem");
    assert!(is_open(&world, id), "outro assunto mantém a decisão aberta");

    say(&world, project, None, "pode ser azul");
    assert!(!is_open(&world, id), "citar uma das opções responde");
}

#[test]
fn resposta_da_decisao_leva_o_pedido_original_ao_agente() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, _) = setup(&world, &sandbox);
    let id = ask_color(&world, project);

    answer(&world, id, "Verde");

    let received = sandbox.received();
    assert!(received.contains("Verde"), "{received}");
    assert!(received.contains(ORIGINAL_REQUEST), "quem retoma precisa do pedido: {received}");
}

#[test]
fn ajustar_plano_proposto_nao_inicia_o_card_e_proibe_implementar() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    let card = world.create(&ember, "Card planejado");
    let saved = world.call(
        &ember,
        "save_item_plan",
        json!({ "item_id": card, "state": "proposto", "proposal": "#plano-pronto\n#lote 1|Base|Meta|Tarefa" }),
    );
    assert!(!saved.is_error, "{}", saved.text);

    say(&world, project, Some(&card), "Ajuste o plano do item \"Card planejado\": quero duas etapas");

    let column = world.db().read_card(project, &card).unwrap().column;
    assert_ne!(column.as_deref(), Some("In progress"), "ajustar o plano não é executar");
    let received = sandbox.received();
    assert!(
        received.contains("Plano ainda não aprovado") || received.contains("Plan not approved yet"),
        "o agente precisa saber que não pode implementar: {received}"
    );
}

#[test]
fn id_de_card_apagado_com_historico_nao_volta() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    let first = world.create(&ember, "Primeiro card");
    say(&world, project, Some(&first), "Alguma novidade neste card?");
    let confirmation = request_deletion(&world, &ember, &first);
    answer(&world, confirmation, COMMAND_CONFIRM_ALLOW);

    let second = world.create(&ember, "Segundo card");
    assert_ne!(first, second, "o id apagado carrega a conversa do card antigo");
}

#[test]
fn prioridade_e_id_publico_valem_nas_tools_de_card() {
    let world = world();
    let project = world.project("prioridade");
    let ember = world.agent("ember", "Ember", project);
    let created = world.call(&ember, "create_card", json!({ "title": "Card urgente", "priority": "Alta" }));
    assert!(!created.is_error, "{}", created.text);
    let card = world.cards(project).into_iter().find(|card| card.title == "Card urgente").expect("card");
    assert_eq!(card.priority.as_deref(), Some("Alta"));

    let coded = world.call(
        &ember,
        "backlog_set_responsible",
        json!({ "item_id": card.id, "agent": "flint", "public_id": "MSG01" }),
    );
    assert!(!coded.is_error, "{}", coded.text);
    let updated = world.call(&ember, "update_card", json!({ "id": "msg01", "effort": 2 }));
    assert!(!updated.is_error, "{}", updated.text);
    let stored = world.db().read_card(project, &card.id).unwrap();
    assert_eq!(stored.effort, Some(2));
}

#[test]
fn gravar_o_card_desatualizado_nao_desfaz_o_envio_para_revisao() {
    let world = world();
    let project = world.project("revisao");
    let flint = world.agent("flint", "Flint", project);
    let id = world.create(&flint, "Mensagens da loja");
    let db = world.db();
    db.advance_card(project, &id, "In progress").unwrap();
    let mut stale = db.read_card(project, &id).unwrap();
    stale.description = Some("Editado na tela".to_string());

    let sent = world.call(&flint, "submit_for_review", json!({ "item_id": id }));
    assert!(!sent.is_error, "{}", sent.text);
    let saved = world.call(
        &flint,
        "app_command_call",
        json!({ "name": "save_backlog_item", "arguments": { "projectId": project, "item": stale } }),
    );
    assert!(!saved.is_error, "{}", saved.text);

    let stored = db.read_card(project, &id).unwrap();
    assert_eq!(stored.column.as_deref(), Some("In review"));
    assert_eq!(stored.description.as_deref(), Some("Editado na tela"));
}
