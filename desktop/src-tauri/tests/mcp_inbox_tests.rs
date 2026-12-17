use serde_json::{json, Value};

use super::backlog_tests::{world, World};
use crate::agents::Agent;
use crate::db::HistoryScope;
use crate::events::{Speaker, VokiaEvent};

const ERROR_TEXT: &str = "Limite esgotado";
const ERROR_TIME: u64 = 1234;
const NO_RETENTION_MS: i64 = 0;
const WEEK_MS: i64 = 7 * 24 * 60 * 60 * 1000;
const PAGE_LIMIT: usize = 50;

// Falhas que o teste cobre: marca de card perdida/vazando para outro projeto, marca que sobrevive à saída do card de
// In review, purge que apaga erro não lido ou deixa o erro lido no histórico, e argumentos do schema ignorados.

fn acks(world: &World, caller: &super::backlog_tests::Caller) -> Vec<Value> {
    let outcome = world.command(caller, "list_inbox_acks", json!({}));
    assert!(!outcome.is_error, "{}", outcome.text);
    serde_json::from_str::<Vec<Value>>(&outcome.text).expect("lista de marcas")
}

fn error_messages(world: &World, project: i64) -> usize {
    world
        .db()
        .load_history_page(project, &HistoryScope::All, None, PAGE_LIMIT)
        .expect("histórico")
        .events
        .iter()
        .filter(|entry| matches!(&entry.event, VokiaEvent::Message { text, .. } if text == ERROR_TEXT))
        .count()
}

fn record_error(world: &World, project: i64) {
    world
        .db()
        .insert_message(
            project,
            Speaker::from(Agent::argo()),
            Speaker::User,
            ERROR_TEXT,
            ERROR_TIME,
            None,
            None,
            None,
            None,
            None,
        )
        .expect("erro de teste");
}

#[test]
fn marca_de_card_em_revisao_vale_so_no_projeto_e_some_quando_o_card_sai_da_revisao() {
    let world = world();
    let a = world.project("a");
    let b = world.project("b");
    let argo_a = world.agent("argo", "Argo", a);
    let argo_b = world.agent("argo", "Argo", b);
    let card = world.create(&argo_a, "Primeiro");
    world.call(&argo_a, "move_card", json!({ "id": card, "column": "In review" }));

    let ack = world.command(
        &argo_a,
        "ack_inbox_item",
        json!({ "projectId": a, "kind": "review", "reference": card }),
    );

    assert!(!ack.is_error, "{}", ack.text);
    let listed = acks(&world, &argo_a);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["kind"], "review");
    assert_eq!(listed[0]["reference"], card.as_str());
    assert!(acks(&world, &argo_b).is_empty(), "a marca não pode vazar para outro projeto");

    world.call(&argo_a, "move_card", json!({ "id": card, "column": "In progress" }));
    assert!(acks(&world, &argo_a).is_empty(), "o card saiu de In review: a marca morre");
}

#[test]
fn erro_lido_continua_no_historico_ate_vencer_e_o_nao_lido_nunca_e_apagado() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    record_error(&world, project);
    world
        .db()
        .insert_message(project, Speaker::from(Agent::argo()), Speaker::User, "outro erro", ERROR_TIME, None, None, None, None, None)
        .expect("segundo erro");
    let ack = world.command(
        &argo,
        "ack_inbox_item",
        json!({ "projectId": project, "kind": "error", "reference": ERROR_TIME.to_string(), "detail": ERROR_TEXT }),
    );
    assert!(!ack.is_error, "{}", ack.text);
    world.command(
        &argo,
        "ack_inbox_item",
        json!({ "projectId": project, "kind": "error", "reference": ERROR_TIME.to_string(), "detail": ERROR_TEXT }),
    );
    assert_eq!(acks(&world, &argo).len(), 1, "marcar duas vezes não duplica");

    world.db().purge_inbox_acks(WEEK_MS).expect("purge sem vencidos");
    assert_eq!(error_messages(&world, project), 1, "dentro do prazo nada é apagado");

    world.db().purge_inbox_acks(NO_RETENTION_MS).expect("purge vencido");

    assert_eq!(error_messages(&world, project), 0, "o erro lido e vencido sai do banco");
    let remaining = world
        .db()
        .load_history_page(project, &HistoryScope::All, None, PAGE_LIMIT)
        .expect("histórico")
        .events;
    assert_eq!(remaining.len(), 1, "o erro que ninguém marcou continua");
    assert!(world.db().list_inbox_acks(Some(project)).expect("marcas").is_empty());
}

#[test]
fn kind_invalido_devolve_o_detalhe_do_serde() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    let outcome = world.command(
        &argo,
        "ack_inbox_item",
        json!({ "projectId": project, "kind": "log", "reference": "x" }),
    );

    assert!(outcome.is_error);
    assert!(outcome.text.contains("kind") || outcome.text.contains("log"), "{}", outcome.text);
}
