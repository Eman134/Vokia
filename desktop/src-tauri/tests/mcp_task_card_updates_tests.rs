use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::backlog_tests::{world, Caller, World};
use super::support::{run, send, Request};
use crate::db::ClearConversationScope;
use crate::orchestrator::emit_backlog_changed;

const PUBLISH_TIMEOUT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(50);
// Maior que o agrupamento de eventos do card: tempo de um reenvio indevido aparecer.
const QUIET: Duration = Duration::from_millis(500);
const PROPOSAL: &str = "Resumo\n#lote 1|Backend|Base pronta|Criar tabela\n#lote 2|Tela|Tela pronta|Criar tela";

fn command(world: &World, who: &Caller, name: &str, arguments: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/call", "params": { "name": name, "arguments": arguments } });
    let reply = run(send(world.port, &Request::post(world.port, &who.token, body))).json();
    let text = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
    assert_ne!(reply["result"]["isError"], json!(true), "{name}: {text}");
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn started(world: &World) -> (i64, Caller) {
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(&argo, "create_card", json!({ "title": "Fluxo" }));
    let plan = world.call(
        &argo,
        "save_item_plan",
        json!({ "item_id": "T1", "state": "vinculado", "proposal": PROPOSAL,
                "plan": { "id": "T1", "name": "Plano", "meta": "" }, "agent": "argo" }),
    );
    assert!(!plan.is_error, "{}", plan.text);
    command(world, &argo, "move_backlog_item", json!({ "projectId": project, "id": "T1", "column": "In progress" }));
    (project, argo)
}

fn updates(world: &World, who: &Caller, project: i64) -> Vec<Value> {
    let cards = command(world, who, "list_task_cards", json!({ "projectId": project, "itemId": "T1" }));
    cards
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|card| card["updates"].as_array().cloned().unwrap_or_default())
        .collect()
}

fn wait_updates(world: &World, who: &Caller, project: i64, moments: &[&str]) -> Vec<Value> {
    let deadline = Instant::now() + PUBLISH_TIMEOUT;
    loop {
        let sent = updates(world, who, project);
        let saved = sent.iter().all(|update| update["id"] != json!(0));
        if saved && sent.iter().map(|update| update["moment"].as_str().unwrap_or_default()).eq(moments.iter().copied()) {
            return sent;
        }
        assert!(Instant::now() < deadline, "esperava {moments:?}, veio {sent:#?}");
        std::thread::sleep(POLL);
    }
}

fn finish_stage(world: &World, who: &Caller, criterion: &str) {
    let marked = world.call(
        who,
        "artifact_set_criterion",
        json!({ "artifact_id": "plano-T1", "criterion_id": criterion, "done": true }),
    );
    assert!(!marked.is_error, "{}", marked.text);
}

#[test]
fn etapa_pronta_envia_outro_card_e_congela_o_anterior_como_estava() {
    let world = world();
    let (project, argo) = started(&world);
    let first = wait_updates(&world, &argo, project, &["andamento"]);
    assert_eq!(first[0]["agent"], json!("argo"));

    finish_stage(&world, &argo, "c1");

    let sent = wait_updates(&world, &argo, project, &["andamento", "andamento"]);
    assert_eq!(sent[0], first[0], "o card antigo não pode mudar depois de congelado");
    assert_ne!(sent[0]["face"]["stages"][0]["column"], json!("In review"));
    assert_eq!(sent[1]["face"]["stages"][0]["column"], json!("In review"));
    assert!(sent[1]["sentAt"].as_i64() >= sent[0]["sentAt"].as_i64());
}

#[test]
fn quadro_republicado_sem_mudanca_relevante_nao_envia_outro_card() {
    let world = world();
    let (project, argo) = started(&world);
    wait_updates(&world, &argo, project, &["andamento"]);

    emit_backlog_changed(world.app.handle(), project).unwrap();
    std::thread::sleep(QUIET);

    wait_updates(&world, &argo, project, &["andamento"]);
}

#[test]
fn pausa_retomada_e_parada_viram_envios_e_limpar_a_conversa_deixa_so_o_atual() {
    let world = world();
    let (project, argo) = started(&world);
    wait_updates(&world, &argo, project, &["andamento"]);
    let run = json!({ "projectId": project, "itemId": "T1" });

    command(&world, &argo, "pause_task_run", run.clone());
    wait_updates(&world, &argo, project, &["andamento", "pausada"]);
    command(&world, &argo, "resume_task_run", run);
    wait_updates(&world, &argo, project, &["andamento", "pausada", "andamento"]);
    command(&world, &argo, "move_backlog_item", json!({ "projectId": project, "id": "T1", "column": "Ready" }));
    let sent = wait_updates(&world, &argo, project, &["andamento", "pausada", "andamento", "parada"]);

    let scope = ClearConversationScope {
        kind: Some("thread".to_string()),
        item_id: Some("T1".to_string()),
        ..Default::default()
    };
    world.db().clear_messages_scoped(project, Some(&scope)).unwrap();
    assert_eq!(updates(&world, &argo, project), [sent[3].clone()]);
}
