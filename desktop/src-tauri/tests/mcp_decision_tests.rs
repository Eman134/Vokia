use serde_json::{json, Value};

use super::backlog_tests::world;
use super::support::{run, send, Request};
use super::*;
use crate::events::DecisionKind;

const REGISTERED: &str = "Decisão registrada. Termine a resposta agora.";
const ALREADY: &str = "Já há uma decisão registrada nesta resposta. Termine a resposta agora.";
const EMPTY_TITLE: &str = "O título da decisão não pode ser vazio.";
const CHOICE_WITHOUT_OPTIONS: &str = "Uma decisão do tipo escolha precisa de opções.";

fn decision(kind: &str, title: &str, options: Value) -> Value {
    json!({ "kind": kind, "title": title, "detail": "Contexto", "options": options })
}

#[test]
fn request_decision_nao_bloqueia_e_grava_a_decisao_no_slot() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    argo.slot.begin(None, None, None);
    let outcome = world.call(
        &argo,
        "request_decision",
        decision("escolha", " Qual caminho? ", json!(["A", " B ", ""])),
    );
    let collected = argo.slot.end();

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(outcome.text, REGISTERED);
    assert_eq!(
        collected.decision,
        Some(SlotDecision {
            kind: DecisionKind::Escolha,
            title: "Qual caminho?".to_string(),
            detail: "Contexto".to_string(),
            options: vec!["A".to_string(), "B".to_string()],
            questions: Vec::new(),
        })
    );
}

#[test]
fn segunda_decisao_na_mesma_resposta_e_erro_e_a_primeira_fica() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    argo.slot.begin(None, None, None);
    world.call(
        &argo,
        "request_decision",
        decision("pergunta", "Primeira", json!([])),
    );
    let second = world.call(
        &argo,
        "request_decision",
        decision("pergunta", "Segunda", json!([])),
    );
    let collected = argo.slot.end();

    assert!(second.is_error);
    assert_eq!(second.text, ALREADY);
    assert_eq!(
        collected.decision.expect("a primeira fica").title,
        "Primeira"
    );
}

#[test]
fn escolha_sem_opcoes_ou_so_com_opcoes_em_branco_e_recusada_e_nada_e_gravado() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    argo.slot.begin(None, None, None);
    for options in [json!([]), json!(["  ", ""])] {
        let outcome = world.call(
            &argo,
            "request_decision",
            decision("escolha", "Qual?", options),
        );
        assert!(outcome.is_error);
        assert_eq!(outcome.text, CHOICE_WITHOUT_OPTIONS);
    }
    let without_field = world.call(
        &argo,
        "request_decision",
        json!({ "kind": "escolha", "title": "Qual?" }),
    );

    assert!(without_field.is_error);
    assert!(argo.slot.end().decision.is_none());
}

#[test]
fn tipo_invalido_e_titulo_vazio_sao_recusados() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    argo.slot.begin(None, None, None);
    let kind = world.call(
        &argo,
        "request_decision",
        decision("talvez", "Qual?", json!([])),
    );
    let title = world.call(
        &argo,
        "request_decision",
        decision("pergunta", "   ", json!([])),
    );

    assert!(kind.is_error);
    assert!(
        kind.text.contains("aprovacao, escolha, pergunta, revisao"),
        "{}",
        kind.text
    );
    assert!(title.is_error);
    assert_eq!(title.text, EMPTY_TITLE);
    assert!(argo.slot.end().decision.is_none());
}

#[test]
fn decisao_de_uma_troca_nao_vaza_para_a_proxima_nem_para_outro_agente() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let lumen = world.agent("lumen", "Lumen", project);

    argo.slot.begin(None, None, None);
    world.call(
        &argo,
        "request_decision",
        decision("pergunta", "Da Argo", json!([])),
    );
    argo.slot.begin(None, None, None);

    assert!(lumen.slot.end().decision.is_none());
    assert!(argo.slot.end().decision.is_none());
}

#[test]
fn tools_list_traz_request_decision_com_os_seis_tipos() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });

    let reply = run(send(
        world.port,
        &Request::post(world.port, &argo.token, body),
    ));
    let tools = reply.json()["result"]["tools"].clone();
    let tool = tools
        .as_array()
        .and_then(|tools| tools.iter().find(|tool| tool["name"] == "request_decision"))
        .unwrap_or_else(|| panic!("sem request_decision: {tools}"));

    assert_eq!(
        tool["inputSchema"]["properties"]["kind"]["enum"],
        json!(["aprovacao", "escolha", "pergunta", "revisao", "acao_manual", "plano", "fast_path"])
    );
    assert_eq!(tool["inputSchema"]["required"], json!(["kind", "title"]));
    assert!(world
        .server
        .tool_names(crate::mcp::ToolScope::Coordinator, false)
        .contains(&"mcp__vokia__request_decision".to_string()));
}

#[test]
fn avaliacao_do_pedido_sempre_oferece_executar_assim_mesmo_ou_promover() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    for options in [json!([]), json!(["Sim", "Não"])] {
        argo.slot.begin(None, None, None);
        let outcome = world.call(&argo, "request_decision", decision("fast_path", "Ajustar o rodapé", options));
        assert!(!outcome.is_error, "{}", outcome.text);
        assert_eq!(
            argo.slot.end().decision.expect("decisão registrada").options,
            vec!["Executar assim mesmo".to_string(), "Promover para card".to_string()]
        );
    }
}

#[test]
fn absorb_junta_confirmacoes_e_fica_com_a_decisao_mais_recente() {
    let first = SlotDecision {
        kind: DecisionKind::Pergunta,
        title: "Antiga".to_string(),
        detail: String::new(),
        options: Vec::new(),
        questions: Vec::new(),
    };
    let second = SlotDecision {
        title: "Nova".to_string(),
        ..first.clone()
    };
    let mut collected = ExchangeOutcome {
        confirmations: vec!["a".to_string()],
        decision: Some(first.clone()),
        ..ExchangeOutcome::default()
    };

    collected.absorb(ExchangeOutcome {
        confirmations: vec!["b".to_string()],
        ..ExchangeOutcome::default()
    });
    assert_eq!(collected.confirmations, ["a", "b"]);
    assert_eq!(collected.decision, Some(first));

    collected.absorb(ExchangeOutcome {
        decision: Some(second.clone()),
        ..ExchangeOutcome::default()
    });
    assert_eq!(collected.decision, Some(second));
}

#[test]
fn worker_lista_e_registra_request_decision() {
    let world = world();
    let project = world.project("a");
    let lumen = world.agent_with_scope("lumen", "Lumen", project, ToolScope::Worker);
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });

    let reply = run(send(world.port, &Request::post(world.port, &lumen.token, body)));
    let tools = reply.json()["result"]["tools"].clone();
    assert!(
        tools.as_array().is_some_and(|list| list.iter().any(|tool| tool["name"] == "request_decision")),
        "worker sem request_decision: {tools}"
    );

    lumen.slot.begin(None, None, None);
    let outcome = world.call(&lumen, "request_decision", decision("pergunta", "Qual estilo?", json!([])));
    let collected = lumen.slot.end();

    assert_eq!(outcome.text, REGISTERED);
    assert_eq!(collected.decision.map(|d| d.title), Some("Qual estilo?".to_string()));
}

// Falhas cobertas: decisão com a triagem inteira no detail, várias perguntas num texto só em vez de itens de
// questions, recusa sem dizer o formato (o agente não sabe como refazer) e a recusa barrando a rodada no formato certo.
#[test]
fn request_decision_recusa_decisao_longa_ou_com_perguntas_no_texto_e_aceita_a_rodada() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    argo.slot.begin(None, None, None);

    let long = world.call(&argo, "request_decision", json!({ "kind": "pergunta", "title": "Triagem T1", "detail": "Inventário. ".repeat(80) }));
    assert!(long.is_error, "detail longo deveria ser recusado");
    assert!(long.text.contains("600") && long.text.contains("request_decision"), "a recusa explica o limite: {}", long.text);

    let mixed = world.call(&argo, "request_decision", json!({
        "kind": "pergunta", "title": "Triagem T1",
        "detail": "Documentação: atualizo junto do lote 4? Meta: quer fixar um percentual?"
    }));
    assert!(mixed.is_error, "perguntas no detail deveriam ir para questions");
    assert!(mixed.text.contains("questions"), "a recusa aponta questions: {}", mixed.text);
    assert!(argo.slot.lock().decision.is_none(), "nada é gravado antes do formato certo");

    let round = world.call(&argo, "request_decision", json!({
        "kind": "pergunta", "title": "Triagem T1", "detail": "Plano gravado no card.",
        "questions": [
            { "title": "Atualizo a documentação junto do lote 4?", "options": ["Sim", "Não"] },
            { "title": "Quer fixar um percentual de redução?" }
        ]
    }));
    assert!(!round.is_error, "{}", round.text);
    let collected = argo.slot.end().decision.expect("rodada registrada");
    assert_eq!(collected.questions.len(), 2);
    assert_eq!(collected.title, "Triagem T1");
}
