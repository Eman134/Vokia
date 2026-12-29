use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tauri::Listener;

use super::backlog_tests::{world, Outcome, World};
use super::support::{run, send, Request};
use crate::events::EVENT_NAME;

const WITHOUT_FIELDS: &str =
    "Informe o novo título ou a nova descrição: sem nenhum dos dois não há o que atualizar.";
const TOO_LONG: &str = "O título do card passa de 200 caracteres.";
const MAX_TITLE: usize = 200;

fn update(world: &World, who: &super::backlog_tests::Caller, arguments: Value) -> Outcome {
    world.call(who, "update_card", arguments)
}

#[test]
fn editar_so_o_titulo_grava_confirma_registra_atividade_e_mantem_a_descricao() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(
        &argo,
        "create_card",
        json!({ "title": "Velho", "description": "Contexto" }),
    );

    let outcome = update(&world, &argo, json!({ "id": "T1", "title": " Novo " }));

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(outcome.text, "Card T1 atualizado: Novo.");
    let card = &world.cards(project)[0];
    assert_eq!(card.title, "Novo");
    assert_eq!(card.description.as_deref(), Some("Contexto"));
    assert_eq!(
        card.activity.last().map(|entry| entry.text.as_str()),
        Some("Argo editou o título.")
    );
}

#[test]
fn editar_so_a_descricao_e_os_dois_de_uma_vez_registram_a_atividade_certa() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(&argo, "create_card", json!({ "title": "Um" }));

    update(
        &world,
        &argo,
        json!({ "id": "T1", "description": "Primeira" }),
    );
    update(
        &world,
        &argo,
        json!({ "id": "T1", "title": "Dois", "description": "Segunda" }),
    );

    let card = &world.cards(project)[0];
    assert_eq!(card.title, "Dois");
    assert_eq!(card.description.as_deref(), Some("Segunda"));
    let activity: Vec<&str> = card
        .activity
        .iter()
        .map(|entry| entry.text.as_str())
        .collect();
    assert_eq!(
        activity[1..],
        [
            "Argo editou a descrição.",
            "Argo editou o título e a descrição."
        ]
    );
}

#[test]
fn chamada_sem_nenhum_campo_ou_so_com_descricao_em_branco_e_recusada() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(
        &argo,
        "create_card",
        json!({ "title": "Um", "description": "Atual" }),
    );

    for arguments in [
        json!({ "id": "um" }),
        json!({ "id": "um", "description": "   " }),
    ] {
        let outcome = update(&world, &argo, arguments);
        assert!(outcome.is_error);
        assert_eq!(outcome.text, WITHOUT_FIELDS);
    }
    assert_eq!(
        world.cards(project)[0].description.as_deref(),
        Some("Atual")
    );
}

#[test]
fn descricao_vazia_junto_de_um_titulo_nao_apaga_a_descricao_atual() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(
        &argo,
        "create_card",
        json!({ "title": "Um", "description": "Atual" }),
    );

    let outcome = update(
        &world,
        &argo,
        json!({ "id": "T1", "title": "Dois", "description": "" }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    let card = &world.cards(project)[0];
    assert_eq!(card.title, "Dois");
    assert_eq!(card.description.as_deref(), Some("Atual"));
}

#[test]
fn titulo_em_branco_e_titulo_acima_de_200_sao_recusados_e_200_exatos_passam() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(&argo, "create_card", json!({ "title": "Um" }));

    let blank = update(&world, &argo, json!({ "id": "T1", "title": "   " }));
    let long = update(
        &world,
        &argo,
        json!({ "id": "T1", "title": "x".repeat(MAX_TITLE + 1) }),
    );
    let exact = update(
        &world,
        &argo,
        json!({ "id": "T1", "title": "y".repeat(MAX_TITLE) }),
    );

    assert!(blank.is_error);
    assert!(long.is_error);
    assert_eq!(long.text, TOO_LONG);
    assert!(!exact.is_error, "{}", exact.text);
    assert_eq!(world.cards(project)[0].title.chars().count(), MAX_TITLE);
}

#[test]
fn card_de_outro_agente_e_recusado_e_o_card_da_troca_atual_e_aceito() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let lumen = world.agent("lumen", "Lumen", project);
    world.call(&lumen, "create_card", json!({ "title": "Do Lumen" }));

    let refused = update(&world, &argo, json!({ "id": "T1", "title": "Roubado" }));
    argo.slot.begin(Some("T1"), None, None);
    let accepted = update(
        &world,
        &argo,
        json!({ "id": "T1", "title": "Da troca" }),
    );
    argo.slot.end();

    assert!(refused.is_error);
    assert_eq!(refused.text, "O card T1 não é seu nem do pedido atual.");
    assert!(!accepted.is_error, "{}", accepted.text);
    assert_eq!(world.cards(project)[0].title, "Da troca");
}

#[test]
fn id_inexistente_e_recusado_e_nada_e_gravado() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(&argo, "create_card", json!({ "title": "Um" }));

    let outcome = update(&world, &argo, json!({ "id": "item-99", "title": "Novo" }));

    assert!(outcome.is_error);
    assert!(outcome.text.contains("item-99"), "{}", outcome.text);
    assert_eq!(world.cards(project)[0].title, "Um");
}

#[test]
fn titulo_duplicado_e_recusado_mas_mudar_so_a_caixa_do_proprio_titulo_passa() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(&argo, "create_card", json!({ "title": "Um" }));
    world.call(&argo, "create_card", json!({ "title": "Dois" }));

    let duplicate = update(&world, &argo, json!({ "id": "T2", "title": " um " }));
    let own_case = update(&world, &argo, json!({ "id": "T2", "title": "DOIS" }));

    assert!(duplicate.is_error);
    assert!(duplicate.text.contains("T1"), "{}", duplicate.text);
    assert!(!own_case.is_error, "{}", own_case.text);
    let titles: Vec<String> = world
        .cards(project)
        .into_iter()
        .map(|card| card.title)
        .collect();
    assert_eq!(titles, ["Um", "DOIS"]);
}

#[test]
fn card_em_ready_e_card_em_done_nao_sao_editados_pelo_agente() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(&argo, "create_card", json!({ "title": "Um" }));

    world
        .db()
        .move_backlog_item(project, "T1", "Ready")
        .expect("o usuário move para Ready");
    let in_ready = update(&world, &argo, json!({ "id": "T1", "title": "Novo" }));
    world
        .db()
        .move_backlog_item(project, "T1", "Done")
        .expect("o usuário move para Done");
    let in_done = update(&world, &argo, json!({ "id": "T1", "title": "Novo" }));

    assert!(in_ready.is_error);
    assert_eq!(
        in_ready.text,
        "O card T1 está em Ready: só o usuário altera."
    );
    assert!(in_done.is_error);
    assert_eq!(in_done.text, "O card T1 já está em Done.");
    assert_eq!(world.cards(project)[0].title, "Um");
}

#[test]
fn card_de_outro_projeto_com_o_mesmo_id_nao_e_tocado() {
    let world = world();
    let first = world.project("a");
    let second = world.project("b");
    let in_first = world.agent("argo", "Argo", first);
    let in_second = world.agent("argo", "Argo", second);
    world.call(&in_first, "create_card", json!({ "title": "Mesmo card" }));
    world.call(&in_second, "create_card", json!({ "title": "Mesmo card" }));

    update(
        &world,
        &in_second,
        json!({ "id": "T1", "title": "Do B editado", "project_id": first }),
    );

    assert_eq!(world.cards(first)[0].title, "Mesmo card");
    assert_eq!(world.cards(second)[0].title, "Do B editado");
}

#[test]
fn confirmacao_vai_ao_slot_e_o_evento_sai_so_quando_algo_mudou() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let sink = events.clone();
    world.app.handle().listen(EVENT_NAME, move |event| {
        sink.lock()
            .unwrap()
            .push(serde_json::from_str(event.payload()).unwrap());
    });
    world.call(&argo, "create_card", json!({ "title": "Um" }));
    argo.slot.begin(None, None, None);

    let changed = update(&world, &argo, json!({ "id": "T1", "title": "Dois" }));
    let same = update(&world, &argo, json!({ "id": "T1", "title": "Dois" }));
    let refused = update(&world, &argo, json!({ "id": "T1" }));
    std::thread::sleep(std::time::Duration::from_millis(300));

    assert_eq!(changed.text, "Card T1 atualizado: Dois.");
    assert_eq!(same.text, "Card T1 já está assim: nada mudou.");
    assert!(refused.is_error);
    assert_eq!(
        argo.slot.end().confirmations,
        ["Card T1 atualizado: Dois."]
    );
    let seen = events.lock().unwrap().clone();
    let backlog = seen
        .iter()
        .filter(|event| event["type"] == json!("backlog-changed"))
        .count();
    assert_eq!(backlog, 2, "{seen:?}");
}

#[test]
fn update_card_aparece_em_tools_list_com_titulo_limitado_e_so_id_obrigatorio() {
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
        .and_then(|tools| tools.iter().find(|tool| tool["name"] == "update_card"))
        .unwrap_or_else(|| panic!("sem update_card: {tools}"));

    assert_eq!(tool["inputSchema"]["required"], json!(["id"]));
    assert_eq!(
        tool["inputSchema"]["properties"]["title"]["maxLength"],
        json!(MAX_TITLE)
    );
    assert!(world
        .server
        .tool_names(crate::mcp::ToolScope::Coordinator, false)
        .contains(&"mcp__vokia__update_card".to_string()));
}

#[test]
fn update_card_com_completed_stage_ids_normaliza_sincroniza_criterios_e_devolve_next_stage() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let sink = events.clone();
    world.app.handle().listen(EVENT_NAME, move |event| {
        sink.lock()
            .unwrap()
            .push(serde_json::from_str(event.payload()).unwrap());
    });

    world.call(&argo, "create_card", json!({ "title": "Fluxo" }));
    let plan = world.call(
        &argo,
        "save_item_plan",
        json!({
            "item_id": "T1",
            "state": "vinculado",
            "proposal": "Resumo\n#lote 1|Backend|Base pronta|Criar tabela\n#lote 2|Revisao|QA ok|Validar fluxo\n#lote 3|Entrega|PR aberto|Finalizar",
            "plan": { "id": "T1", "name": "Plano", "meta": "~20min" },
            "agent": "argo"
        }),
    );
    assert!(!plan.is_error, "{}", plan.text);

    let step1 = update(
        &world,
        &argo,
        json!({ "id": "T1", "completed_stage_ids": ["T1.1"] }),
    );
    assert!(!step1.is_error, "{}", step1.text);
    let body1: Value = serde_json::from_str(&step1.text).expect("json step1");
    assert_eq!(body1["itemId"], json!("T1"));
    assert_eq!(body1["completedStages"], json!(["plano-T1.1"]));
    assert_eq!(body1["nextStage"]["stageId"], json!("plano-T1.2"));

    let step2 = update(
        &world,
        &argo,
        json!({ "id": "T1", "completed_stage_ids": ["plano-T1.2", "c3"] }),
    );
    assert!(!step2.is_error, "{}", step2.text);
    let body2: Value = serde_json::from_str(&step2.text).expect("json step2");
    assert_eq!(body2["completedStages"], json!(["plano-T1.2", "plano-T1.3"]));
    assert_eq!(body2["nextStage"], Value::Null);

    let stage_columns: Vec<(String, Option<String>)> = world
        .cards(project)
        .into_iter()
        .filter(|card| card.id.starts_with("plano-T1."))
        .map(|card| (card.id, card.column))
        .collect();
    for stage in ["plano-T1.1", "plano-T1.2", "plano-T1.3"] {
        assert!(
            stage_columns.iter().any(|(id, col)| {
                id == stage && col.as_deref().is_some_and(crate::db::is_stage_finished)
            }),
            "etapa {stage} deveria estar finalizada (In review/Done): {stage_columns:?}"
        );
    }

    let criteria: Vec<(String, bool)> = world
        .db()
        .list_artifacts(project)
        .unwrap()
        .into_iter()
        .flat_map(|artifact| artifact.criteria)
        .map(|criterion| (criterion.id, criterion.done))
        .collect();
    for cid in ["c1", "c2", "c3"] {
        assert!(
            criteria.iter().any(|(id, done)| id == cid && *done),
            "critério {cid} deveria estar marcado: {criteria:?}"
        );
    }

    std::thread::sleep(std::time::Duration::from_millis(300));
    let seen = events.lock().unwrap().clone();
    assert!(seen.iter().any(|e| e["type"] == json!("backlog-changed")), "{seen:?}");
    assert!(seen.iter().any(|e| e["type"] == json!("artifacts-changed")), "{seen:?}");
}

#[test]
fn update_card_com_completed_stage_ids_ignora_vazios_e_mantem_next_stage_pendente() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(&argo, "create_card", json!({ "title": "Fluxo" }));
    world.call(
        &argo,
        "save_item_plan",
        json!({
            "item_id": "T1",
            "state": "vinculado",
            "proposal": "Resumo\n#lote 1|Backend|Base pronta|Criar tabela",
            "plan": { "id": "T1", "name": "Plano", "meta": "~10min" },
            "agent": "argo"
        }),
    );

    let outcome = update(
        &world,
        &argo,
        json!({ "id": "T1", "completed_stage_ids": ["", "   "] }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    let body: Value = serde_json::from_str(&outcome.text).expect("json");
    assert_eq!(body["completedStages"], json!([]));
    assert_eq!(body["nextStage"]["stageId"], json!("plano-T1.1"));
}

#[test]
fn vokia_cli_update_card_com_effort_e_completed_stage_ids_e_delegate_notify_false() {
    let bin = {
        let bin_name = if cfg!(windows) { "vokia-cli.exe" } else { "vokia-cli" };
        option_env!("CARGO_BIN_EXE_vokia-cli")
            .map(std::path::PathBuf::from)
            .filter(|p| p.exists())
            .or_else(|| {
                std::env::var("CARGO_TARGET_DIR")
                    .ok()
                    .map(|dir| std::path::PathBuf::from(dir).join("debug").join(bin_name))
                    .filter(|p| p.exists())
            })
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|exe| exe.parent().and_then(|p| p.parent()).map(|d| d.join(bin_name)))
                    .filter(|p| p.exists())
            })
            .unwrap_or_else(|| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("target")
                    .join("debug")
                    .join(bin_name)
            })
    };
    assert!(bin.exists(), "vokia-cli não encontrado em {:?}", bin);

    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(&argo, "create_card", json!({ "title": "CLI Card" }));
    world.call(
        &argo,
        "save_item_plan",
        json!({
            "item_id": "T1",
            "state": "vinculado",
            "proposal": "Resumo\n#lote 1|Backend|Base pronta|Criar tabela",
            "plan": { "id": "T1", "name": "Plano", "meta": "~10min" },
            "agent": "argo"
        }),
    );

    let output = run(async {
        tokio::process::Command::new(&bin)
            .args([
                "update-card",
                "--id",
                "T1",
                "--effort",
                "5",
                "--completed-stage-ids",
                "plano-T1.1",
            ])
            .env("VOKIA_URL", world.server.url())
            .env("VOKIA_TOKEN", argo.token.as_str())
            .output()
            .await
    })
    .expect("vokia-cli update-card executa");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "stdout={stdout} stderr={stderr}");
    assert_eq!(world.cards(project)[0].effort, Some(5));
}
