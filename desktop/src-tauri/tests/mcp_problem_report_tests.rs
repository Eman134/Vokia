use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tauri::Listener;

use super::backlog_tests::{world, World};
use super::support::{run, send, Request};
use super::*;
use crate::events::EVENT_NAME;

const RECORDED_PT: &str =
    "Problema registrado e uma decisão foi aberta para o usuário. Encerre sua resposta agora e aguarde a escolha dele.";
const RECORDED_EN: &str =
    "Problem recorded and a decision was opened for the user. End your reply now and wait for their choice.";
const SHOWN_PT: &str =
    "Problema registrado e mostrado ao usuário. Continue se puder; se não, termine dizendo o bloqueio.";
const PROBLEM: &str = "O arquivo .env.example citado no card não existe no repositório";

fn with_language(world: &World, language: &str) {
    world
        .db()
        .save_setting("app_language", language)
        .expect("idioma do teste");
}

fn recorded_problems(world: &World, project: i64) -> Vec<(String, Option<String>, String)> {
    let conn = world.db().conn().expect("conn");
    let mut statement = conn
        .prepare(
            "SELECT agent, item_id, payload_json FROM orchestration_events \
             WHERE project_id = ?1 AND event_type = 'harness_problem' ORDER BY id",
        )
        .expect("consulta");
    statement
        .query_map([project], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("linhas")
        .map(|row| row.expect("linha"))
        .collect()
}

fn listen_events(world: &World) -> Arc<Mutex<Vec<Value>>> {
    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let sink = events.clone();
    world.app.handle().listen(EVENT_NAME, move |event| {
        sink.lock()
            .unwrap()
            .push(serde_json::from_str(event.payload()).unwrap());
    });
    events
}

fn tools_list(world: &World, who: &backlog_tests::Caller) -> Vec<Value> {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    let reply = run(send(world.port, &Request::post(world.port, &who.token, body)));
    reply.json()["result"]["tools"].as_array().cloned().expect("lista")
}

#[test]
fn relato_com_card_fica_no_historico_no_card_e_abre_decisao_para_o_usuario() {
    let world = world();
    with_language(&world, "pt-BR");
    let project = world.project("a");
    let argo = world.leader(project);
    let card = world.create(&argo, "Configurar ambiente");
    let events = listen_events(&world);

    let outcome = world.call(
        &argo,
        "report_problem",
        json!({ "problem": format!("  {PROBLEM}  "), "item_id": card }),
    );
    std::thread::sleep(std::time::Duration::from_millis(300));

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(outcome.text, RECORDED_PT);
    let recorded = recorded_problems(&world, project);
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, "argo");
    assert_eq!(recorded[0].1.as_deref(), Some(card.as_str()));
    let payload: Value = serde_json::from_str(&recorded[0].2).expect("payload JSON");
    assert_eq!(payload["problem"], PROBLEM);

    let read = world.call(&argo, "read_card", json!({ "id": card }));
    assert!(read.text.contains(&format!("Problema relatado por Argo: {PROBLEM}")), "{}", read.text);

    let seen = events.lock().unwrap().clone();
    assert!(seen.iter().all(|event| event["type"] != "error"), "{seen:?}");
    assert!(
        seen.iter().any(|event| event["type"] == "backlog-changed"),
        "{seen:?}"
    );
    let decision = argo.slot.lock().decision.clone().expect("decisão aberta");
    assert_eq!(decision.kind, crate::events::DecisionKind::Escolha);
    assert_eq!(decision.title, "Argo relatou um problema");
    assert_eq!(decision.detail, PROBLEM);
    assert_eq!(decision.options, ["Resolver sozinho", "Seguir com a equipe atual"]);
}

#[test]
fn relato_com_decisao_pendente_cai_no_aviso_sem_perder_a_decisao() {
    let world = world();
    with_language(&world, "pt-BR");
    let project = world.project("a");
    let argo = world.leader(project);
    let pending = world.call(
        &argo,
        "request_decision",
        json!({ "kind": "aprovacao", "title": "Posso seguir?" }),
    );
    assert!(!pending.is_error, "{}", pending.text);
    let events = listen_events(&world);

    let outcome = world.call(&argo, "report_problem", json!({ "problem": PROBLEM }));
    std::thread::sleep(std::time::Duration::from_millis(300));

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(outcome.text, SHOWN_PT);
    assert_eq!(argo.slot.lock().decision.clone().expect("pendente").title, "Posso seguir?");
    let seen = events.lock().unwrap().clone();
    assert!(
        seen.iter().any(|event| event["type"] == "error"
            && event["message"] == json!(format!("Argo relatou um problema: {PROBLEM}"))),
        "{seen:?}"
    );
}

#[test]
fn relato_vazio_ou_com_card_inexistente_e_recusado_sem_gravar() {
    let world = world();
    with_language(&world, "pt-BR");
    let project = world.project("a");
    let argo = world.leader(project);

    let empty = world.call(&argo, "report_problem", json!({ "problem": "   " }));
    let unknown = world.call(
        &argo,
        "report_problem",
        json!({ "problem": PROBLEM, "item_id": "nao-existe" }),
    );
    let missing = world.call(&argo, "report_problem", json!({}));

    assert!(empty.is_error);
    assert_eq!(empty.text, "Descreva o problema em problem.");
    assert!(unknown.is_error);
    assert_eq!(unknown.text, "O item nao-existe não existe no backlog deste projeto.");
    assert!(missing.is_error);
    assert!(missing.text.contains("missing field `problem`"), "{}", missing.text);
    assert!(recorded_problems(&world, project).is_empty());
}

#[test]
fn relato_sem_card_vale_para_worker_e_responde_no_idioma_do_app() {
    let world = world();
    with_language(&world, "en-US");
    let project = world.project("a");
    let lumen = world.agent_with_scope("lumen", "Lumen", project, ToolScope::Worker);

    let listed = tools_list(&world, &lumen);
    let report = listed
        .iter()
        .find(|tool| tool["name"] == "report_problem")
        .expect("report_problem no tools/list do worker");
    assert!(
        report["description"].as_str().unwrap().starts_with("Reports to the user"),
        "{report}"
    );
    assert_eq!(report["inputSchema"]["required"], json!(["problem"]));

    let outcome = world.call(&lumen, "report_problem", json!({ "problem": PROBLEM }));

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(outcome.text, RECORDED_EN);
    let recorded = recorded_problems(&world, project);
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, "lumen");
    assert_eq!(recorded[0].1, None);
}

#[test]
fn tools_list_publica_as_descricoes_no_idioma_do_app() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);

    with_language(&world, "en-US");
    let english = tools_list(&world, &argo);
    with_language(&world, "pt-BR");
    let portuguese = tools_list(&world, &argo);

    let description = |tools: &[Value], name: &str| {
        tools
            .iter()
            .find(|tool| tool["name"] == name)
            .and_then(|tool| tool["description"].as_str())
            .unwrap_or_else(|| panic!("{name} fora do tools/list"))
            .to_string()
    };
    assert!(description(&english, "delegate").starts_with("Delegates to another agent (up to 5 per reply"));
    assert!(description(&portuguese, "delegate").starts_with("Delega a outro agente (até 5 por resposta"));
    let english_plan = description(&english, "save_item_plan");
    let portuguese_plan = description(&portuguese, "save_item_plan");
    assert!(english_plan.contains(crate::plan_proposal::plan_protocol_hint(crate::i18n::Locale::EnUs)));
    assert!(portuguese_plan.contains(crate::plan_proposal::plan_protocol_hint(crate::i18n::Locale::PtBr)));
    let effort = english
        .iter()
        .find(|tool| tool["name"] == "update_card")
        .map(|tool| tool["inputSchema"]["properties"]["effort"]["description"].clone())
        .expect("update_card");
    assert_eq!(effort, "Fibonacci effort (1, 2, 3, 5, 8 or 13).");
    let names = |tools: &[Value]| -> Vec<String> {
        tools.iter().map(|tool| tool["name"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(names(&english), names(&portuguese));
}
