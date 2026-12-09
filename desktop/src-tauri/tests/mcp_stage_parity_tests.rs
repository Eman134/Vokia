use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tauri::Listener;

use super::backlog_tests::{world, Caller, Outcome, World};
use super::support::{run, send, Request};
use crate::events::EVENT_NAME;

const EVENT_SETTLE: Duration = Duration::from_millis(300);
const PROPOSAL: &str = "Resumo\n#lote 1|Backend|Base pronta|Criar tabela\n#lote 2|Tela|Tela pronta|Criar tela\n#lote 3|Entrega|PR aberto|Finalizar";
const STAGE_1: &str = "plano-T1.1";
const STAGE_2: &str = "plano-T1.2";
const STAGE_3: &str = "plano-T1.3";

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

fn record_events(world: &World) -> Arc<Mutex<Vec<Value>>> {
    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let sink = events.clone();
    world.app.handle().listen(EVENT_NAME, move |event| {
        sink.lock()
            .unwrap()
            .push(serde_json::from_str(event.payload()).unwrap());
    });
    events
}

fn planned(world: &World) -> (i64, Caller) {
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    world.call(&axiom, "create_card", json!({ "title": "Fluxo" }));
    let plan = world.call(
        &axiom,
        "save_item_plan",
        json!({
            "item_id": "T1",
            "state": "vinculado",
            "proposal": PROPOSAL,
            "plan": { "id": "T1", "name": "Plano", "meta": "~20min" },
            "agent": "axiom"
        }),
    );
    assert!(!plan.is_error, "{}", plan.text);
    (project, axiom)
}

fn column(world: &World, project: i64, id: &str) -> String {
    world
        .cards(project)
        .into_iter()
        .find(|card| card.id == id)
        .and_then(|card| card.column)
        .unwrap_or_else(|| panic!("sem card {id}"))
}

fn criterion(world: &World, project: i64, id: &str) -> bool {
    world
        .db()
        .plan_criteria(project, "T1")
        .unwrap()
        .into_iter()
        .find(|criterion| criterion.id == id)
        .unwrap_or_else(|| panic!("sem critério {id}"))
        .done
}

fn stage_state(world: &World, project: i64, id: &str) -> Option<String> {
    world.db().task_stage(project, id).unwrap().map(|stage| stage.state)
}

fn move_card(world: &World, who: &Caller, project: i64, id: &str, column: &str) {
    let outcome = command(
        world,
        who,
        "move_backlog_item",
        json!({ "projectId": project, "id": id, "column": column }),
    );
    assert!(!outcome.is_error, "{}", outcome.text);
}

fn emitted(events: &Arc<Mutex<Vec<Value>>>, kind: &str) -> Vec<Value> {
    std::thread::sleep(EVENT_SETTLE);
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|event| event["type"] == json!(kind))
        .cloned()
        .collect()
}

#[test]
fn marcar_e_desmarcar_criterio_pela_tool_move_a_etapa_e_a_linha_da_task_e_avisa_a_etapa() {
    let world = world();
    let (project, axiom) = planned(&world);
    world.db().start_plan_stage(project, STAGE_1, "kairo", "impl", None).unwrap();
    let events = record_events(&world);

    let marked = world.call(
        &axiom,
        "artifact_set_criterion",
        json!({ "artifact_id": "plano-T1", "criterion_id": "c1", "done": true }),
    );

    assert!(!marked.is_error, "{}", marked.text);
    assert_eq!(column(&world, project, STAGE_1), "In review");
    assert_eq!(stage_state(&world, project, STAGE_1).as_deref(), Some("concluida"));
    let stages = emitted(&events, "task-stage");
    assert!(
        stages.iter().any(|event| event["stage"]["itemId"] == json!(STAGE_1)
            && event["stage"]["state"] == json!("concluida")),
        "{stages:?}"
    );

    let unmarked = world.call(
        &axiom,
        "artifact_set_criterion",
        json!({ "artifact_id": "plano-T1", "criterion_id": "c1", "done": false }),
    );

    assert!(!unmarked.is_error, "{}", unmarked.text);
    assert_eq!(column(&world, project, STAGE_1), "In progress");
    assert_eq!(stage_state(&world, project, STAGE_1).as_deref(), Some("em_andamento"));
    assert!(!criterion(&world, project, "c1"));
}

#[test]
fn mover_etapa_pelo_commands_call_leva_criterio_e_linha_da_task_em_cada_coluna() {
    let world = world();
    let (project, axiom) = planned(&world);
    world.db().start_plan_stage(project, STAGE_1, "kairo", "impl", None).unwrap();
    let events = record_events(&world);

    move_card(&world, &axiom, project, STAGE_1, "In review");
    assert!(criterion(&world, project, "c1"));
    assert_eq!(stage_state(&world, project, STAGE_1).as_deref(), Some("concluida"));

    move_card(&world, &axiom, project, STAGE_1, "In progress");
    assert!(!criterion(&world, project, "c1"));
    assert_eq!(stage_state(&world, project, STAGE_1).as_deref(), Some("em_andamento"));

    move_card(&world, &axiom, project, STAGE_1, "Done");
    assert!(criterion(&world, project, "c1"));
    assert_eq!(stage_state(&world, project, STAGE_1).as_deref(), Some("concluida"));
    assert!(!emitted(&events, "artifacts-changed").is_empty());

    move_card(&world, &axiom, project, STAGE_1, "Backlog");
    assert!(!criterion(&world, project, "c1"));
    assert_eq!(stage_state(&world, project, STAGE_1), None);
    assert!(
        !emitted(&events, "orchestration-changed").is_empty(),
        "a tela precisa recarregar o fluxo quando a linha da etapa sai"
    );
}

#[test]
fn etapa_aguardando_o_usuario_continua_aguardando_ao_ir_para_in_progress() {
    let world = world();
    let (project, axiom) = planned(&world);
    world.db().start_plan_stage(project, STAGE_1, "kairo", "impl", None).unwrap();
    world.db().set_task_stage_state(project, STAGE_1, "aguardando").unwrap();

    move_card(&world, &axiom, project, STAGE_1, "In progress");

    assert_eq!(stage_state(&world, project, STAGE_1).as_deref(), Some("aguardando"));
}

#[test]
fn etapa_em_done_ao_lado_de_etapas_no_backlog_poe_o_pai_em_andamento() {
    let world = world();
    let (project, axiom) = planned(&world);
    assert_eq!(column(&world, project, "T1"), "Ready");

    move_card(&world, &axiom, project, STAGE_1, "Done");

    assert_eq!(column(&world, project, STAGE_2), "Backlog");
    assert_eq!(column(&world, project, STAGE_3), "Backlog");
    assert_eq!(column(&world, project, "T1"), "In progress");
}

#[test]
fn card_vivo_conta_os_criterios_do_plano_quando_o_card_nao_tem_os_proprios() {
    let world = world();
    let (project, axiom) = planned(&world);
    move_card(&world, &axiom, project, STAGE_1, "In review");
    std::thread::sleep(EVENT_SETTLE);

    let outcome = command(
        &world,
        &axiom,
        "get_task_card",
        json!({ "projectId": project, "itemId": "T1" }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    let card: Value = serde_json::from_str(&outcome.text).expect("json do card vivo");
    assert_eq!(card["criteriaTotal"], json!(3), "{card}");
    assert_eq!(card["criteriaDone"], json!(1), "{card}");
    assert_eq!(card["stages"][0]["column"], json!("In review"), "{card}");
}

#[test]
fn mover_card_sem_plano_nao_cria_linha_de_etapa_nem_toca_criterios() {
    let world = world();
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    world.call(&axiom, "create_card", json!({ "title": "Solto" }));
    let events = record_events(&world);

    move_card(&world, &axiom, project, "T1", "In progress");

    assert_eq!(column(&world, project, "T1"), "In progress");
    assert_eq!(stage_state(&world, project, "T1"), None);
    assert!(emitted(&events, "task-stage").is_empty());
    assert!(emitted(&events, "orchestration-changed").is_empty());
}
