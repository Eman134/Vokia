use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tauri::{Listener, Manager};

use super::support::{build_app, port_of, run, send, Request};
use super::*;
use crate::agents::Agent;
use crate::db::{DbState, NewProject};
use crate::events::EVENT_NAME;

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

const MAX_TITLE: usize = 200;
const TOO_LONG: &str = "O título do card passa de 200 caracteres.";
const NO_CARDS: &str = "Nenhum card.";

pub(super) struct World {
    pub(super) app: tauri::App,
    pub(super) dir: PathBuf,
    pub(super) server: McpServer,
    pub(super) port: u16,
}

impl Drop for World {
    fn drop(&mut self) {
        super::support::remove_app_data(&self.app);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(super) struct Caller {
    pub(super) token: Token,
    pub(super) slot: ExchangeSlot,
    pub(super) project_id: i64,
}

pub(super) struct Outcome {
    pub(super) is_error: bool,
    pub(super) text: String,
}

pub(super) fn world() -> World {
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-mcp-backlog-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::SeqCst)
    ));
    let app = build_app(&dir);
    let server = tauri::async_runtime::block_on(McpServer::start()).expect("servidor MCP");
    server.attach(app.handle().clone());
    let port = port_of(&server);
    World {
        app,
        dir,
        server,
        port,
    }
}

// Sem provedor padrão no app: o mundo em que agentes trabalham tem o LLM padrão escolhido pelo usuário.
pub(super) fn world_with_default_llm() -> World {
    let world = world();
    let target = crate::orchestrator::fallback::LlmTarget {
        cli: "claude".to_string(),
        model_tier: None,
        model: None,
        reasoning_effort: None,
    };
    world
        .db()
        .save_setting(
            crate::db::SETTING_ACTIVE_LLM,
            &serde_json::to_string(&target).expect("LLM padrão"),
        )
        .expect("LLM padrão salvo");
    world
}

impl World {
    pub(super) fn db(&self) -> &crate::db::Db {
        self.app
            .state::<DbState>()
            .inner()
            .db()
            .expect("banco de teste aberto")
    }

    pub(super) fn project(&self, name: &str) -> i64 {
        self.project_at(name, &format!("C:/projetos/{name}"))
    }

    // Projeto na pasta do teste: arquivo gravado ali não sai do projeto e não pede confirmação.
    pub(super) fn project_in_dir(&self, name: &str) -> i64 {
        self.project_at(name, &self.dir.to_string_lossy())
    }

    pub(super) fn project_at(&self, name: &str, path: &str) -> i64 {
        self.db()
            .insert_project(&NewProject {
                name,
                symbol: "folder",
                description: "",
                path,
                origin_kind: "folder",
                origin_repo: None,
            })
            .expect("o projeto deveria ser criado")
            .id
    }

    pub(super) fn leader_name(&self) -> String {
        let team = self
            .app
            .state::<crate::agents::AgentRegistry>()
            .team()
            .expect("o elenco do teste deveria carregar");
        team.name_of(&crate::agents::Agent::argo()).to_string()
    }

    pub(super) fn leader(&self, project_id: i64) -> Caller {
        self.agent(
            crate::agents::Agent::argo().as_str(),
            &self.leader_name(),
            project_id,
        )
    }

    pub(super) fn agent(&self, id: &str, name: &str, project_id: i64) -> Caller {
        self.agent_with_scope(id, name, project_id, ToolScope::Coordinator)
    }

    pub(super) fn agent_with_scope(
        &self,
        id: &str,
        name: &str,
        project_id: i64,
        scope: ToolScope,
    ) -> Caller {
        self.register(id, name, project_id, scope, None)
    }

    pub(super) fn agent_in_room(&self, id: &str, name: &str, project_id: i64, room_id: &str) -> Caller {
        self.register(id, name, project_id, ToolScope::Coordinator, Some(room_id.to_string()))
    }

    fn register(&self, id: &str, name: &str, project_id: i64, scope: ToolScope, room_id: Option<String>) -> Caller {
        let slot = ExchangeSlot::default();
        let token = self
            .server
            .register(Binding {
                room_id,
                project_id,
                agent: Agent::from_stored(id).expect("agente"),
                agent_name: name.to_string(),
                slot: slot.clone(),
                scope,
                shell: None,
            })
            .expect("token");
        Caller {
            token,
            slot,
            project_id,
        }
    }

    pub(super) fn command(&self, who: &Caller, name: &str, arguments: Value) -> Outcome {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/call", "params": { "name": name, "arguments": arguments } });
        let reply = run(send(self.port, &Request::post(self.port, &who.token, body)));
        let json = reply.json();
        assert_eq!(reply.status, 200, "{}", reply.body);
        Outcome {
            is_error: json["result"]["isError"]
                .as_bool()
                .unwrap_or_else(|| panic!("sem result.isError: {}", reply.body)),
            text: json["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        }
    }

    pub(super) fn call(&self, who: &Caller, tool: &str, arguments: Value) -> Outcome {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": arguments } });
        let reply = run(send(self.port, &Request::post(self.port, &who.token, body)));
        let json = reply.json();
        assert_eq!(reply.status, 200, "{}", reply.body);
        Outcome {
            is_error: json["result"]["isError"]
                .as_bool()
                .unwrap_or_else(|| panic!("sem result.isError: {}", reply.body)),
            text: json["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        }
    }

    pub(super) fn cards(&self, project_id: i64) -> Vec<crate::db::BacklogItem> {
        self.db().list_backlog(project_id).unwrap().items
    }

    pub(super) fn create(&self, who: &Caller, title: &str) -> String {
        let outcome = self.call(who, "create_card", json!({ "title": title }));
        assert!(!outcome.is_error, "{}", outcome.text);
        self.cards(who.project_id)
            .iter()
            .find(|card| card.title == title)
            .map(|card| card.id.clone())
            .expect("o card criado deveria existir")
    }
}

#[test]
fn create_card_grava_no_projeto_do_binding_com_o_agente_dono_e_confirma_na_frase() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    let outcome = world.call(
        &argo,
        "create_card",
        json!({ "title": "Revisar login", "description": "Checar o token" }),
    );

    assert!(!outcome.is_error);
    assert_eq!(outcome.text, "Card T1 criado: Revisar login.");
    let card = &world.cards(project)[0];
    assert_eq!(card.who, "argo");
    assert_eq!(card.origin, "agente");
    assert_eq!(card.state, "triagem");
    assert_eq!(card.description.as_deref(), Some("Checar o token"));
    assert_eq!(card.activity[0].text, "Argo criou o card na conversa.");
}

#[test]
fn move_card_aceita_coluna_em_minuscula_e_grava_a_forma_canonica() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let id = world.create(&argo, "Um");

    let outcome = world.call(
        &argo,
        "move_card",
        json!({ "id": id, "column": "in progress" }),
    );

    assert!(!outcome.is_error);
    assert_eq!(outcome.text, "Card T1 movido para In progress.");
    assert_eq!(
        world.cards(project)[0].column.as_deref(),
        Some("In progress")
    );
}

#[test]
fn move_card_para_a_coluna_atual_avisa_sem_mudar_nem_confirmar_no_slot() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let id = world.create(&argo, "Um");
    argo.slot.lock().confirmations.clear();
    argo.slot.lock().changed = false;

    let outcome = world.call(&argo, "move_card", json!({ "id": id, "column": "Backlog" }));

    assert!(!outcome.is_error);
    assert_eq!(outcome.text, "Card T1 já está em Backlog.");
    assert!(!argo.slot.lock().changed);
    assert!(argo.slot.lock().confirmations.is_empty());
}

#[test]
fn read_card_devolve_coluna_dono_origem_descricao_e_atividade() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(
        &argo,
        "create_card",
        json!({ "title": "Um", "description": "Detalhe" }),
    );

    let outcome = world.call(&argo, "read_card", json!({ "id": "T1" }));

    assert!(!outcome.is_error);
    let lines: Vec<&str> = outcome.text.lines().collect();
    assert_eq!(
        &lines[..5],
        [
            "Card T1: Um",
            "Coluna: Backlog",
            "Dono: argo",
            "Origem: agente",
            "Descrição: Detalhe"
        ]
    );
    assert!(
        lines[5].ends_with("Argo criou o card na conversa."),
        "{}",
        lines[5]
    );
}

#[test]
fn list_backlog_lista_do_mais_novo_para_o_mais_antigo_e_filtra_por_coluna() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.create(&argo, "Primeiro");
    let second = world.create(&argo, "Segundo");
    world.call(
        &argo,
        "move_card",
        json!({ "id": second, "column": "In review" }),
    );

    let all = world.call(&argo, "list_backlog", json!({}));
    let done = world.call(&argo, "list_backlog", json!({ "column": "in review" }));
    let ready = world.call(&argo, "list_backlog", json!({ "column": "Ready" }));

    assert_eq!(
        all.text,
        "T2 | Segundo | In review | argo | agente\nT1 | Primeiro | Backlog | argo | agente"
    );
    assert_eq!(done.text, "T2 | Segundo | In review | argo | agente");
    assert_eq!((ready.is_error, ready.text.as_str()), (false, NO_CARDS));
}

#[test]
fn list_backlog_de_projeto_sem_cards_responde_nenhum_card_sem_erro() {
    let world = world();
    let project = world.project("vazio");
    let argo = world.agent("argo", "Argo", project);

    let outcome = world.call(&argo, "list_backlog", json!({}));

    assert!(!outcome.is_error);
    assert_eq!(outcome.text, NO_CARDS);
}

#[test]
fn recusas_do_banco_voltam_como_is_error_com_a_frase_e_nada_e_gravado() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let lumen = world.agent("lumen", "Lumen", project);
    let own = world.create(&argo, "Da Argo");
    let foreign = world.create(&lumen, "Do Lumen");
    let closed = world.create(&argo, "Fechado");
    world
        .db()
        .move_backlog_item(project, &closed, "Done")
        .unwrap();
    let before = world.cards(project).len();

    let cases = [
        (
            "Ready",
            "move_card",
            json!({ "id": own, "column": "Ready" }),
            "Agente não move card para Ready.".to_string(),
        ),
        (
            "card alheio",
            "move_card",
            json!({ "id": foreign, "column": "In progress" }),
            format!("O card {foreign} não é seu nem do pedido atual."),
        ),
        (
            "id inexistente",
            "move_card",
            json!({ "id": "item-999", "column": "In review" }),
            "O item item-999 não existe no backlog deste projeto.".to_string(),
        ),
        (
            "título duplicado",
            "create_card",
            json!({ "title": "  da ARGO " }),
            format!("Já existe o card {own} com esse título."),
        ),
        (
            "Done não volta",
            "move_card",
            json!({ "id": closed, "column": "In progress" }),
            format!("O card {closed} já está em Done."),
        ),
        (
            "coluna inexistente",
            "move_card",
            json!({ "id": own, "column": "Review" }),
            "O backlog não tem a coluna \"Review\".".to_string(),
        ),
    ];
    for (label, tool, arguments, phrase) in cases {
        let outcome = world.call(&argo, tool, arguments);

        assert!(outcome.is_error, "{label}");
        assert_eq!(outcome.text, phrase, "{label}");
    }
    assert_eq!(world.cards(project).len(), before);
    assert_eq!(column(&world, project, &own), "Backlog");
    assert_eq!(column(&world, project, &closed), "Done");
}

fn column(world: &World, project: i64, id: &str) -> String {
    world
        .cards(project)
        .into_iter()
        .find(|card| card.id == id)
        .and_then(|card| card.column)
        .expect("card com coluna")
}

#[test]
fn o_card_do_pedido_atual_no_slot_pode_ser_movido_mesmo_com_outro_dono() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let lumen = world.agent("lumen", "Lumen", project);
    let foreign = world.create(&lumen, "Do Lumen");

    argo.slot.begin(Some(&foreign), None, None);
    let outcome = world.call(
        &argo,
        "move_card",
        json!({ "id": foreign, "column": "In progress" }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(column(&world, project, &foreign), "In progress");
}

#[test]
fn project_id_e_agent_nos_argumentos_sao_ignorados() {
    let world = world();
    let mine = world.project("minha");
    let other = world.project("outra");
    let argo = world.agent("argo", "Argo", mine);
    let lumen = world.agent("lumen", "Lumen", mine);
    let davis = world.create(&lumen, "Do Lumen");

    let created = world.call(
        &argo,
        "create_card",
        json!({ "title": "Injetado", "project_id": other, "projectId": other, "agent": "lumen" }),
    );
    let moved = world.call(
        &argo,
        "move_card",
        json!({ "id": davis, "column": "Done", "agent": "lumen", "project_id": other }),
    );

    assert!(!created.is_error, "{}", created.text);
    let card = world
        .cards(mine)
        .into_iter()
        .find(|card| card.title == "Injetado")
        .expect("no projeto do binding");
    assert_eq!(card.who, "argo");
    assert!(world.cards(other).is_empty());
    assert!(moved.is_error);
    assert_eq!(column(&world, mine, &davis), "Backlog");
}

#[test]
fn titulo_com_mais_de_200_caracteres_e_recusado_e_com_exatamente_200_e_aceito() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    let over = world.call(
        &argo,
        "create_card",
        json!({ "title": "a".repeat(MAX_TITLE + 1) }),
    );
    let created_after_over = world.cards(project).len();
    let exact = world.call(
        &argo,
        "create_card",
        json!({ "title": "é".repeat(MAX_TITLE) }),
    );

    assert!(over.is_error);
    assert_eq!(over.text, TOO_LONG);
    assert_eq!(created_after_over, 0);
    assert!(!exact.is_error, "{}", exact.text);
    assert_eq!(world.cards(project).len(), 1);
}

#[test]
fn card_de_outro_projeto_com_o_mesmo_id_nao_aparece_nem_se_confunde() {
    let world = world();
    let first = world.project("a");
    let second = world.project("b");
    let in_a = world.agent("argo", "Argo", first);
    let in_b = world.agent("argo", "Argo", second);
    world.create(&in_a, "Mesmo card");

    let missing = world.call(&in_b, "read_card", json!({ "id": "T1" }));
    let moved = world.call(
        &in_b,
        "move_card",
        json!({ "id": "T1", "column": "Done" }),
    );
    world.create(&in_b, "Mesmo card");
    let read_b = world.call(&in_b, "read_card", json!({ "id": "T1" }));
    let list_b = world.call(&in_b, "list_backlog", json!({}));

    assert_eq!(
        (missing.is_error, missing.text.as_str()),
        (true, "O item T1 não existe no backlog deste projeto.")
    );
    assert!(moved.is_error);
    assert!(
        read_b.text.starts_with("Card T1: Mesmo card"),
        "{}",
        read_b.text
    );
    assert_eq!(list_b.text, "T1 | Mesmo card | Backlog | argo | agente");
    assert_eq!(column(&world, first, "T1"), "Backlog");
}

#[test]
fn argumentos_fora_do_schema_voltam_como_is_error() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    let outcome = world.call(&argo, "create_card", json!({ "description": "sem título" }));

    assert!(outcome.is_error);
    assert_eq!(
        outcome.text,
        "Argumentos inválidos para create_card (missing field `title`): confira o schema da ferramenta."
    );
    assert!(world.cards(project).is_empty());
}

#[test]
fn tools_list_traz_as_ferramentas_e_move_card_nao_oferece_ready() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });

    let reply = run(send(
        world.port,
        &Request::post(world.port, &argo.token, body),
    ));

    let tools = reply.json()["result"]["tools"]
        .as_array()
        .cloned()
        .expect("lista");
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "list_backlog",
            "read_card",
            "create_card",
            "move_card",
            "update_card",
            "backlog_add_label",
            "backlog_remove_label",
            "backlog_set_responsible",
            "submit_for_review",
            "backlog_archive_item",
            "backlog_restore_item",
            "backlog_delete_item",
            "request_decision",
            "propose_request",
            "delegate",
            "get_variables",
            "set_variable",
            "save_item_plan",
            "artifact_set_criterion",
            "artifact",
            "list_movements",
            "post_channel_message",
            "memory_graph_query",
            "memory_graph_save",
            "report_problem",
            "firecrawl",
            "app_commands_list",
            "app_command_call"
        ]
    );
    assert_eq!(names.len(), 28);
    assert!(tools
        .iter()
        .all(|tool| tool["inputSchema"]["additionalProperties"] == json!(false)));
    let columns: Vec<&str> = tools[3]["inputSchema"]["properties"]["column"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|column| column.as_str().unwrap())
        .collect();
    assert_eq!(columns, ["Backlog", "In progress", "In review"]);
    assert_eq!(
        world.server.tool_names(ToolScope::Coordinator, false),
        [
            "mcp__vokia__list_backlog",
            "mcp__vokia__read_card",
            "mcp__vokia__create_card",
            "mcp__vokia__move_card",
            "mcp__vokia__update_card",
            "mcp__vokia__backlog_add_label",
            "mcp__vokia__backlog_remove_label",
            "mcp__vokia__backlog_set_responsible",
            "mcp__vokia__submit_for_review",
            "mcp__vokia__backlog_archive_item",
            "mcp__vokia__backlog_restore_item",
            "mcp__vokia__backlog_delete_item",
            "mcp__vokia__request_decision",
            "mcp__vokia__propose_request",
            "mcp__vokia__delegate",
            "mcp__vokia__get_variables",
            "mcp__vokia__set_variable",
            "mcp__vokia__save_item_plan",
            "mcp__vokia__artifact_set_criterion",
            "mcp__vokia__artifact",
            "mcp__vokia__list_movements",
            "mcp__vokia__post_channel_message",
            "mcp__vokia__memory_graph_query",
            "mcp__vokia__memory_graph_save",
            "mcp__vokia__report_problem",
            "mcp__vokia__firecrawl",
            "mcp__vokia__app_commands_list",
            "mcp__vokia__app_command_call"
        ]
    );
}

#[test]
fn sucesso_grava_confirmacao_no_slot_e_emite_um_evento_so_quando_algo_mudou() {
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
    world.call(
        &argo,
        "move_card",
        json!({ "id": "um", "column": "Backlog" }),
    );
    world.call(
        &argo,
        "move_card",
        json!({ "id": "T1", "column": "Ready" }),
    );
    world.call(&argo, "read_card", json!({ "id": "T1" }));
    world.call(
        &argo,
        "move_card",
        json!({ "id": "T1", "column": "In review" }),
    );
    std::thread::sleep(std::time::Duration::from_millis(300));

    let slot = argo.slot.lock();
    assert!(slot.changed);
    assert_eq!(slot.confirmations.len(), 3, "{:?}", slot.confirmations);
    assert_eq!(slot.confirmations[0], "Card T1 criado: Um.");
    assert!(slot.confirmations[1].starts_with("<!-- vokia:card:"));
    assert_eq!(slot.confirmations[2], "Card T1 movido para In review.");
    let seen: Vec<Value> = events.lock().unwrap().clone();
    let backlog: Vec<&Value> = seen
        .iter()
        .filter(|event| event["type"] == json!("backlog-changed"))
        .collect();
    assert_eq!(backlog.len(), 2, "{seen:?}");
    assert!(backlog
        .iter()
        .all(|event| event["projectId"] == json!(project)));
}

#[test]
fn confirmacao_da_troca_sai_no_end_e_o_slot_fica_vazio_depois_do_envio() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    argo.slot.begin(None, None, None);
    world.call(&argo, "create_card", json!({ "title": "Um" }));
    let collected = argo.slot.end().confirmations;
    let again = argo.slot.end().confirmations;

    assert_eq!(collected.len(), 2, "{collected:?}");
    assert_eq!(collected[0], "Card T1 criado: Um.");
    assert!(collected[1].starts_with("<!-- vokia:card:"));
    assert!(again.is_empty());
    assert!(!argo.slot.lock().changed);
    assert!(argo.slot.lock().confirmations.is_empty());
}

#[test]
fn confirmacao_nao_coletada_de_uma_troca_nao_vaza_para_a_proxima() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    argo.slot.begin(None, None, None);
    world.call(&argo, "create_card", json!({ "title": "Um" }));
    // A troca caiu antes do end(): a seguinte começa do zero.
    argo.slot.begin(None, None, None);
    let collected = argo.slot.end().confirmations;

    assert!(collected.is_empty(), "{collected:?}");
    assert!(!argo.slot.lock().changed);
}

#[test]
fn card_do_pedido_so_vale_dentro_da_troca_e_deixa_de_valer_depois_do_end() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let lumen = world.agent("lumen", "Lumen", project);
    let foreign = world.create(&lumen, "Do Lumen");

    argo.slot.begin(Some(&foreign), None, None);
    argo.slot.end();
    let outcome = world.call(
        &argo,
        "move_card",
        json!({ "id": foreign, "column": "In progress" }),
    );

    assert!(outcome.is_error);
    assert_eq!(
        outcome.text,
        format!("O card {foreign} não é seu nem do pedido atual.")
    );
}

const PLAN_PROPOSAL: &str = "Resumo\n#lote 1|Base|Base pronta|Criar tabela\n#lote 2|Tela|Tela funcionando";

fn linked_plan_arguments(card: &str) -> Value {
    json!({
        "item_id": card,
        "state": "vinculado",
        "proposal": PLAN_PROPOSAL,
        "plan": { "id": card, "name": "Plano", "meta": "proposta aceita" },
        "agent": "argo"
    })
}

fn criteria_of(world: &World, project: i64) -> Vec<(String, bool)> {
    world
        .db()
        .list_artifacts(project)
        .unwrap()
        .into_iter()
        .flat_map(|artifact| artifact.criteria)
        .map(|criterion| (criterion.id, criterion.done))
        .collect()
}

#[test]
fn save_item_plan_vinculado_pelo_mcp_cria_os_filhos_e_marca_a_troca_como_alterada() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let card = world.create(&argo, "Login");
    argo.slot.lock().changed = false;

    let outcome = world.call(&argo, "save_item_plan", linked_plan_arguments(&card));

    assert!(!outcome.is_error, "{}", outcome.text);
    let mut ids: Vec<String> = world
        .cards(project)
        .into_iter()
        .map(|item| item.id)
        .filter(|id| id.starts_with("plano-"))
        .collect();
    ids.sort();
    assert_eq!(
        ids,
        [
            format!("plano-{card}.1"),
            format!("plano-{card}.1.1"),
            format!("plano-{card}.2")
        ]
    );
    let parent = world.cards(project).into_iter().find(|item| item.id == card).unwrap();
    let children = parent.children.expect("o card deveria ter progresso");
    assert_eq!((children.total, children.done), (2, 0));
    assert!(argo.slot.lock().changed);
}

#[test]
fn artifact_set_criterion_marca_responde_com_a_frase_e_aparece_marcado_na_leitura() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let card = world.create(&argo, "Login");
    world.call(&argo, "save_item_plan", linked_plan_arguments(&card));

    let outcome = world.call(
        &argo,
        "artifact_set_criterion",
        json!({ "artifact_id": format!("plano-{card}"), "criterion_id": "c1", "done": true }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(outcome.text, format!("Critério c1 do plano plano-{card} marcado."));
    assert_eq!(
        criteria_of(&world, project),
        [("c1".to_string(), true), ("c2".to_string(), false)]
    );

    let undone = world.call(
        &argo,
        "artifact_set_criterion",
        json!({ "artifact_id": format!("plano-{card}"), "criterion_id": "c1", "done": false }),
    );
    assert_eq!(undone.text, format!("Critério c1 do plano plano-{card} desmarcado."));
    assert_eq!(criteria_of(&world, project)[0], ("c1".to_string(), false));
}

#[test]
fn artifact_set_criterion_com_criterio_ou_plano_inexistente_volta_como_erro_com_a_frase() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let card = world.create(&argo, "Login");
    world.call(&argo, "save_item_plan", linked_plan_arguments(&card));

    let wrong_criterion = world.call(
        &argo,
        "artifact_set_criterion",
        json!({ "artifact_id": format!("plano-{card}"), "criterion_id": "c9", "done": true }),
    );
    let wrong_plan = world.call(
        &argo,
        "artifact_set_criterion",
        json!({ "artifact_id": "plano-item-99", "criterion_id": "c1", "done": true }),
    );

    assert!(wrong_criterion.is_error);
    assert_eq!(wrong_criterion.text, "O critério c9 não existe neste plano.");
    assert!(wrong_plan.is_error);
    assert_eq!(wrong_plan.text, "O artefato plano-item-99 não existe neste projeto.");
    assert_eq!(
        criteria_of(&world, project),
        [("c1".to_string(), false), ("c2".to_string(), false)]
    );
}

#[test]
fn artifact_set_criterion_de_outro_projeto_e_recusado_e_done_invalido_volta_como_argumento_invalido() {
    let world = world();
    let project_a = world.project("a");
    let project_b = world.project("b");
    let axiom_a = world.agent("Argo", "Argo", project_a);
    let axiom_b = world.agent("Argo", "Argo", project_b);
    let card = world.create(&axiom_a, "Login");
    world.call(&axiom_a, "save_item_plan", linked_plan_arguments(&card));

    let foreign = world.call(
        &axiom_b,
        "artifact_set_criterion",
        json!({ "artifact_id": format!("plano-{card}"), "criterion_id": "c1", "done": true }),
    );
    let bad_done = world.call(
        &axiom_a,
        "artifact_set_criterion",
        json!({ "artifact_id": format!("plano-{card}"), "criterion_id": "c1", "done": "sim" }),
    );
    let missing_done = world.call(
        &axiom_a,
        "artifact_set_criterion",
        json!({ "artifact_id": format!("plano-{card}"), "criterion_id": "c1" }),
    );

    assert!(foreign.is_error);
    assert_eq!(foreign.text, format!("O artefato plano-{card} não existe neste projeto."));
    for outcome in [bad_done, missing_done] {
        assert!(outcome.is_error);
        assert!(
            outcome.text.starts_with("Argumentos inválidos para artifact_set_criterion ("),
            "{}",
            outcome.text
        );
    }
    assert_eq!(criteria_of(&world, project_a)[0], ("c1".to_string(), false));
}

#[test]
fn app_commands_list_com_dominio_roles_retorna_apenas_os_quatro_comandos_com_schemas() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    let outcome = world.call(
        &argo,
        "app_commands_list",
        json!({ "domain": "roles" }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    let list: Vec<Value> = serde_json::from_str(&outcome.text).expect("JSON array");
    assert_eq!(list.len(), 4);

    let names: Vec<&str> = list
        .iter()
        .map(|cmd| cmd["name"].as_str().expect("name"))
        .collect();
    assert_eq!(names, ["role_list", "role_create", "role_update", "role_delete"]);

    for cmd in &list {
        assert_eq!(cmd["domain"], "roles");
        assert!(cmd["description"].is_string());
        assert_eq!(cmd["inputSchema"]["type"], "object");
    }
}

#[test]
fn app_command_call_sem_name_ou_uionly_ou_inexistente_retorna_erro_e_comando_valido_executa() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    // 1. tools/call para app_command_call sem name -> erro claro (-32602)
    let body_sem_name = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "app_command_call",
            "arguments": {}
        }
    });
    let reply_sem_name = run(send(world.port, &Request::post(world.port, &argo.token, body_sem_name)));
    let json_sem_name = reply_sem_name.json();
    assert_eq!(json_sem_name["error"]["code"], -32602);
    assert_eq!(
        json_sem_name["error"]["message"],
        "falta o nome do comando em app_command_call"
    );

    // 2. tools/call para app_command_call com name: "pick_folder" (UiOnly) -> isError: true
    let outcome_uionly = world.call(
        &argo,
        "app_command_call",
        json!({ "name": "pick_folder" }),
    );
    assert!(outcome_uionly.is_error);
    assert_eq!(
        outcome_uionly.text,
        "Comando exclusivo da interface gráfica (não disponível via MCP/CLI)."
    );

    // 3. tools/call para app_command_call com name: "inexistente" -> isError: true
    let outcome_inexistente = world.call(
        &argo,
        "app_command_call",
        json!({ "name": "inexistente" }),
    );
    assert!(outcome_inexistente.is_error);
    assert_eq!(outcome_inexistente.text, "comando desconhecido: inexistente");

    // 4. Execução de comando administrativo válido via app_command_call
    let outcome_valido = world.call(
        &argo,
        "app_command_call",
        json!({ "name": "role_list" }),
    );
    assert!(!outcome_valido.is_error, "{}", outcome_valido.text);
}

#[test]
fn meta_tools_e_commands_list_e_commands_call_sem_regressao_nas_tools_existentes() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    // 1. McpServer::tool_names() inclui mcp__vokia__app_commands_list e mcp__vokia__app_command_call
    let tool_names = world.server.tool_names(ToolScope::Coordinator, false);
    assert!(tool_names.iter().any(|name| name == "mcp__vokia__app_commands_list"));
    assert!(tool_names.iter().any(|name| name == "mcp__vokia__app_command_call"));
    assert_eq!(tool_names.len(), 28);

    // 2. commands/list aceita filtro por domínio
    let body_list = json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "commands/list",
        "params": { "domain": "roles" }
    });
    let reply_list = run(send(world.port, &Request::post(world.port, &argo.token, body_list)));
    let commands = reply_list.json()["result"]["commands"].as_array().cloned().expect("commands");
    assert_eq!(commands.len(), 4);

    // 3. commands/call direto continua funcionando
    let body_call = json!({
        "jsonrpc": "2.0",
        "id": 11,
        "method": "commands/call",
        "params": {
            "name": "role_list",
            "arguments": {}
        }
    });
    let reply_call = run(send(world.port, &Request::post(world.port, &argo.token, body_call)));
    assert_eq!(reply_call.status, 200);
    assert_eq!(reply_call.json()["result"]["isError"], false);

    // 4. Tool existente de backlog continua funcionando
    let card_id = world.create(&argo, "Verificação regressão");
    assert!(!card_id.is_empty());
}

#[test]
fn app_commands_list_e_commands_list_retornam_when_to_use_e_schema_com_filtro_domain() {
    let world = world();
    let project = world.project("mcp3");
    let argo = world.agent("argo", "Argo", project);

    // 1. app_commands_list sem filtro devolve comandos com when_to_use preenchido
    let outcome_todos = world.call(
        &argo,
        "app_commands_list",
        json!({}),
    );
    assert!(!outcome_todos.is_error);
    let json_todos: Value = serde_json::from_str(&outcome_todos.text).expect("json app_commands_list");
    let cmds = json_todos.as_array().expect("array commands");
    assert!(!cmds.is_empty());
    for cmd in cmds {
        let when = cmd["when_to_use"].as_str().unwrap_or_default();
        assert!(!when.is_empty(), "when_to_use vazio no comando {}", cmd["name"]);
        assert!(cmd["inputSchema"].is_object(), "schema ausente no comando {}", cmd["name"]);
    }

    // 2. app_commands_list com filtro domain: roles devolve os 4 comandos expostos a agentes (role_delete exige confirmação)
    let outcome_roles = world.call(
        &argo,
        "app_commands_list",
        json!({ "domain": "roles" }),
    );
    assert!(!outcome_roles.is_error);
    let json_roles: Value = serde_json::from_str(&outcome_roles.text).expect("json app_commands_list roles");
    let roles_cmds = json_roles.as_array().expect("array roles");
    assert_eq!(roles_cmds.len(), 4);
    for cmd in roles_cmds {
        assert_eq!(cmd["domain"], "roles");
        let when = cmd["when_to_use"].as_str().unwrap_or_default();
        assert!(!when.is_empty());
    }

    // 3. commands/list via JSON-RPC também retorna when_to_use
    let body_list = json!({
        "jsonrpc": "2.0",
        "id": 99,
        "method": "commands/list",
        "params": { "domain": "agents" }
    });
    let reply_list = run(send(world.port, &Request::post(world.port, &argo.token, body_list)));
    assert_eq!(reply_list.status, 200);
    let agents_cmds = reply_list.json()["result"]["commands"].as_array().cloned().expect("agents commands");
    assert!(!agents_cmds.is_empty());
    for cmd in &agents_cmds {
        assert_eq!(cmd["domain"], "agents");
        assert!(!cmd["when_to_use"].as_str().unwrap_or_default().is_empty());
    }
}

include!("artifact_commands_tests.rs");

include!("resume_flow_tests.rs");

// Falhas cobertas: worker sem caminho para os comandos de protótipo (o agente desiste da tarefa), worker alcançando
// comandos administrativos por app_command_call, e a listagem do worker vazando domínios administrativos.
#[test]
fn worker_alcanca_comandos_de_prototipo_por_app_command_call_sem_os_administrativos() {
    let world = world();
    let project = world.project("worker_commands");
    let flint = world.agent_with_scope("flint", "Flint", project, ToolScope::Worker);
    let argo = world.agent("argo", "Argo", project);
    let run = |who: &Caller, name: &str, arguments: Value| {
        world.call(who, "app_command_call", json!({ "name": name, "arguments": arguments }))
    };

    let created = run(&flint, "create_artifact", json!({ "kind": "prototipo", "title": "Landing", "body": "<!DOCTYPE html><html><body><h1>Oi</h1></body></html>" }));
    assert!(!created.is_error, "{}", created.text);
    let id = serde_json::from_str::<Value>(&created.text).expect("artefato")["id"].as_str().expect("id").to_string();
    let put = run(&flint, "prototype_put_frame", json!({ "id": id, "frameId": "frame-mobile", "title": "Mobile", "html": "<!DOCTYPE html><html><body><p>m</p></body></html>" }));
    assert!(!put.is_error, "{}", put.text);
    let read = run(&flint, "prototype_read_layers", json!({ "id": id }));
    assert!(!read.is_error, "{}", read.text);

    let denied = run(&flint, "list_agents", json!({}));
    assert!(denied.is_error, "worker não deveria executar comando administrativo");
    assert!(denied.text.contains("list_agents") && denied.text.contains("artifacts"), "{}", denied.text);
    assert!(!run(&argo, "list_agents", json!({})).is_error, "coordenador perdeu o comando administrativo");

    let map = run(&flint, "get_orchestration", json!({}));
    assert!(!map.is_error, "quem planeja precisa do mapa do time: {}", map.text);
    assert!(map.text.contains("teams"), "{}", map.text);

    let listed = |who: &Caller| -> Vec<String> {
        let outcome = world.call(who, "app_commands_list", json!({}));
        assert!(!outcome.is_error, "{}", outcome.text);
        let commands: Vec<Value> = serde_json::from_str(&outcome.text).expect("lista de comandos");
        commands.iter().filter_map(|command| command["name"].as_str().map(str::to_string)).collect()
    };
    let worker_commands = listed(&flint);
    assert!(worker_commands.iter().any(|name| name == "create_artifact"));
    assert!(worker_commands.iter().any(|name| name == "get_orchestration"), "{worker_commands:?}");
    assert!(!worker_commands.iter().any(|name| name == "list_agents"), "{worker_commands:?}");
    assert!(listed(&argo).iter().any(|name| name == "list_agents"));
}

// Falha coberta: artefato criado por comando do app (app_command_call, commands/call) ficava só como link no texto,
// sem o cartão com miniatura que a tool `artifact` já mandava para a conversa.
#[test]
fn artefato_criado_por_comando_do_app_manda_o_cartao_para_a_conversa() {
    let world = world();
    let project = world.project("command_card");
    let flint = world.agent_with_scope("flint", "Flint", project, ToolScope::Worker);
    let argo = world.agent("argo", "Argo", project);
    let new_prototype = |title: &str| json!({ "kind": "prototipo", "title": title, "body": "<!DOCTYPE html><html><body><h1>Oi</h1></body></html>" });
    let card_of = |who: &Caller, title: &str| {
        who.slot.lock().confirmations.iter().find(|marker| marker.starts_with("<!-- vokia:card:") && marker.contains(title)).cloned()
    };

    let via_tool = world.call(&flint, "app_command_call", json!({ "name": "create_artifact", "arguments": new_prototype("Landing") }));
    assert!(!via_tool.is_error, "{}", via_tool.text);
    let card = card_of(&flint, "Landing").expect("cartão do protótipo criado por app_command_call");
    assert!(card.contains("\"kind\":\"prototipo\""), "{card}");
    assert!(card.contains("\"type\":\"artifact\""), "{card}");

    let via_commands = world.command(&argo, "create_artifact", new_prototype("Painel"));
    assert!(!via_commands.is_error, "{}", via_commands.text);
    assert!(card_of(&argo, "Painel").is_some(), "cartão ausente em commands/call");

    let read = world.command(&argo, "list_artifacts", json!({}));
    assert!(!read.is_error, "{}", read.text);
    assert_eq!(argo.slot.lock().confirmations.len(), 1, "só a criação gera cartão");
}

#[test]
fn entidades_criadas_por_comando_do_app_e_memoria_mandam_marcador_de_redirecionamento() {
    let world = world();
    let project = world.project("entity_redirect_markers");
    let argo = world.agent("argo", "Argo", project);
    let find_marker = |entity_type: &str, needle: &str| {
        argo.slot
            .lock()
            .confirmations
            .iter()
            .find(|marker| {
                marker.starts_with("<!-- vokia:card:")
                    && marker.contains(&format!("\"type\":\"{entity_type}\""))
                    && marker.contains(needle)
            })
            .cloned()
    };

    let card = world.command(
        &argo,
        "create_backlog_item",
        json!({ "request": { "title": "Ajustar seleção de projeto", "origin": "conversa" } }),
    );
    assert!(!card.is_error, "{}", card.text);
    assert!(
        find_marker("backlog", "Ajustar seleção de projeto").is_some(),
        "card criado via create_backlog_item deve gerar marcador"
    );

    let channel = world.command(
        &argo,
        "create_channel",
        json!({ "name": "onboarding", "members": ["argo", "lumen"] }),
    );
    assert!(!channel.is_error, "{}", channel.text);
    assert!(
        find_marker("channel", "onboarding").is_some(),
        "canal criado deve gerar marcador"
    );

    let milestone = world.command(
        &argo,
        "create_sprint",
        json!({ "name": "Entrega 1" }),
    );
    assert!(!milestone.is_error, "{}", milestone.text);
    assert!(
        find_marker("milestone", "Entrega 1").is_some(),
        "milestone criado deve gerar marcador"
    );

    let group = world.command(
        &argo,
        "create_artifact_group",
        json!({ "name": "Specs" }),
    );
    assert!(!group.is_error, "{}", group.text);
    assert!(
        find_marker("artifact_group", "Specs").is_some(),
        "grupo de artefatos criado deve gerar marcador"
    );

    let role = world.command(
        &argo,
        "role_create",
        json!({ "draft": { "name": "Revisor UX", "description": "Revê fluxos", "instructions": "Foque em clareza." } }),
    );
    assert!(!role.is_error, "{}", role.text);
    assert!(
        find_marker("role", "Revisor UX").is_some(),
        "papel criado deve gerar marcador"
    );

    let memory = world.command(
        &argo,
        "save_project_memory",
        json!({ "fact": "Projeto usa Tailwind v4 com tokens semânticos" }),
    );
    assert!(!memory.is_error, "{}", memory.text);
    assert!(
        find_marker("memory", "Projeto usa Tailwind v4").is_some(),
        "memória salva via comando deve gerar marcador"
    );

    let graph_memory = world.call(
        &argo,
        "memory_graph_save",
        json!({ "fact": "Navegação lateral não desmarca projeto ao clicar duas vezes" }),
    );
    assert!(!graph_memory.is_error, "{}", graph_memory.text);
    assert!(
        find_marker("memory", "Navegação lateral").is_some(),
        "memória salva via memory_graph_save deve gerar marcador"
    );
}

#[test]
fn worker_lista_so_as_ferramentas_de_trabalho_e_coordenador_lista_todas() {
    let world = world();
    let project = world.project("a");
    let names_for = |caller: &Caller| -> Vec<String> {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
        let reply = run(send(world.port, &Request::post(world.port, &caller.token, body)));
        reply.json()["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .map(|tool| tool["name"].as_str().expect("name").to_string())
            .collect()
    };

    let worker = names_for(&world.agent_with_scope("flint", "Flint", project, ToolScope::Worker));
    let coordinator = names_for(&world.agent("argo", "Argo", project));

    for on_demand in ["get_orchestration", "list_agents"] {
        assert!(!coordinator.iter().any(|name| name == on_demand), "{on_demand} só por app_command_call");
    }
    for admin in [
        "list_movements",
        "backlog_archive_item",
        "backlog_restore_item",
        "backlog_delete_item",
    ] {
        assert!(!worker.iter().any(|name| name == admin), "worker não deveria ver {admin}");
        assert!(coordinator.iter().any(|name| name == admin), "coordenador perdeu {admin}");
    }
    for work in [
        "read_card", "delegate", "set_variable", "artifact_set_criterion", "request_decision", "save_item_plan",
        "app_commands_list", "app_command_call",
    ] {
        assert!(worker.iter().any(|name| name == work), "worker perdeu {work}");
    }
    assert_eq!(worker.len(), 24);
    assert_eq!(coordinator.len(), 28);
}

#[test]
fn read_card_e_list_backlog_expoem_closed_at() {
    let world = world();
    let project = world.project("closed-at-mcp");
    let caller = world.leader(project);
    let created = world
        .db()
        .create_card(
            project,
            &crate::db::NewCard {
                title: "Card concluído MCP".to_string(),
                description: None,
                origin: "usuario".to_string(),
                links: Vec::new(),
            },
        )
        .unwrap();
    world.db().close_card(project, &created.id, "usuario").unwrap();

    let read_res = world.call(&caller, "read_card", json!({ "id": created.id }));
    assert!(!read_res.is_error, "read_card falhou: {}", read_res.text);
    assert!(
        read_res.text.contains("closedAt"),
        "read_card deve expor closedAt: {}",
        read_res.text
    );

    let list_res = world.call(&caller, "list_backlog", json!({ "column": "Done" }));
    assert!(!list_res.is_error, "list_backlog falhou: {}", list_res.text);
    assert!(
        list_res.text.contains("closedAt"),
        "list_backlog deve expor closedAt: {}",
        list_res.text
    );
}

#[test]
fn save_item_plan_grava_o_public_id_enviado_em_snake_case() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let card = world.create(&argo, "Filtro");

    let outcome = world.call(
        &argo,
        "save_item_plan",
        json!({ "item_id": card, "state": "proposto", "proposal": PLAN_PROPOSAL, "public_id": "FIL01" }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    let saved = world.cards(project).into_iter().find(|item| item.id == card).expect("card");
    assert_eq!(saved.public_id.as_deref(), Some("FIL01"));
}

const PLAN_COPY_FACT: &str = "Triagem do login: #plano-pronto\n#estimativa ~1h\n#lote 1|Base|Base pronta|Criar tabela";

fn memory_facts(world: &World, project: i64) -> Vec<String> {
    world
        .db()
        .list_project_memories(project)
        .unwrap()
        .into_iter()
        .map(|memory| memory.fact)
        .collect()
}

#[test]
fn save_item_plan_pelo_mcp_grava_na_memoria_so_a_referencia_ao_plano() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let card = world.create(&argo, "Login com refresh token");

    let outcome = world.call(
        &argo,
        "save_item_plan",
        json!({ "item_id": card, "state": "proposto", "proposal": PLAN_PROPOSAL }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
    let facts = memory_facts(&world, project);
    assert_eq!(facts.len(), 1, "{facts:?}");
    let fact = &facts[0];
    assert!(fact.contains(&format!("plano-{card}")), "{fact}");
    assert!(fact.contains("artifact(op=\"read\""), "{fact}");
    assert!(fact.contains("Login com refresh token"), "{fact}");
    assert!(!fact.contains("#lote") && !fact.contains("Criar tabela"), "{fact}");
}

#[test]
fn memory_graph_save_pelo_mcp_recusa_copia_de_plano_e_orienta_a_referencia() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let card = world.create(&argo, "Login");

    let outcome = world.call(
        &argo,
        "memory_graph_save",
        json!({ "fact": PLAN_COPY_FACT, "category": "decisao", "card_id": card }),
    );

    assert!(outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains(&format!("plano-{card}")), "{}", outcome.text);
    assert!(outcome.text.contains("artifact(op=\"read\""), "{}", outcome.text);
    assert!(memory_facts(&world, project).is_empty());
}

#[test]
fn memory_graph_save_pelo_mcp_recusa_copia_de_artefato_e_aceita_a_referencia() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let body = "O checkout parcela em até doze vezes sem juros quando o total passa de cem reais, e a parcela mínima é de vinte reais para cartões de crédito nacionais.";
    let document = world
        .db()
        .create_artifact_document(
            project,
            crate::db::NewArtifactDocument {
                kind: "especificacao".to_string(),
                title: "Spec de parcelamento".to_string(),
                summary: Some("Regras de parcelas".to_string()),
                body: Some(format!("# Parcelas\n\n{body}\n")),
                file_path: None,
                tags: Vec::new(),
                author: Some("argo".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    let copy = world.call(
        &argo,
        "memory_graph_save",
        json!({ "fact": format!("Regra de parcelas: {body}"), "category": "decisao" }),
    );

    assert!(copy.is_error, "{}", copy.text);
    assert!(copy.text.contains(&document.id), "{}", copy.text);
    assert!(memory_facts(&world, project).is_empty());

    let reference = format!(
        "Regras de parcelamento do checkout ficam no artefato {} (Spec de parcelamento); leia o original com get_artifact.",
        document.id
    );
    let saved = world.call(
        &argo,
        "memory_graph_save",
        json!({ "fact": reference, "category": "decisao" }),
    );

    assert!(!saved.is_error, "{}", saved.text);
    assert_eq!(memory_facts(&world, project), [reference]);
}

#[test]
fn memory_graph_save_pelo_mcp_aceita_convencao_que_cita_o_protocolo_de_plano() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let fact = "Planos seguem o protocolo #plano-pronto com uma linha #lote <n>|<título>|<meta>|<tarefas> por etapa.";

    let outcome = world.call(&argo, "memory_graph_save", json!({ "fact": fact, "category": "padrao" }));

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(memory_facts(&world, project), [fact]);
}

#[test]
fn comandos_de_entrega_respondem_pelo_commands_call_em_listas_vazias_e_erros_localizados() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let id = world.create(&argo, "Revisar");
    let locale = crate::i18n::locale_from_app(world.app.handle());

    let events = world.command(&argo, "list_orch_events", json!({ "projectId": project }));
    assert!(!events.is_error, "{}", events.text);
    assert!(serde_json::from_str::<Value>(&events.text).unwrap().is_array());

    let returned = world.command(
        &argo,
        "return_card_with_comments",
        json!({ "projectId": project, "itemId": id, "comments": [{ "path": "a.rs", "line": 3, "text": "  " }] }),
    );
    assert!(returned.is_error);
    assert!(returned.text.contains(crate::i18n::text(locale, "commandsExt.delivery.returnReasonRequired")), "{}", returned.text);

    let status = world.command(&argo, "get_card_git_status", json!({ "projectId": project, "itemId": id }));
    assert!(!status.is_error, "{}", status.text);
    let status: Value = serde_json::from_str(&status.text).unwrap();
    assert_eq!(status["ciStatus"], "none");
    assert_eq!(status["hasWorktree"], false);

    let pr = world.command(&argo, "check_card_pr", json!({ "projectId": project, "itemId": id }));
    // Depende da máquina: com `gh` pronto o erro é a falta do PR; sem ele o relatório explica o motivo.
    if pr.is_error {
        assert!(pr.text.contains(crate::i18n::text(locale, "orchestrator.prWatch.noPrNorBranch")), "{}", pr.text);
    } else {
        let pr: Value = serde_json::from_str(&pr.text).unwrap();
        let reasons = ["orchestrator.prWatch.ghMissing", "orchestrator.prWatch.ghNotAuthenticated"];
        assert!(reasons.iter().any(|key| pr["ghReason"] == crate::i18n::text(locale, key)), "{pr}");
    }

    let accepted = world.command(&argo, "accept_card_review", json!({ "projectId": project, "itemId": id }));
    assert!(!accepted.is_error, "{}", accepted.text);
    let card = &world.cards(project)[0];
    assert!(card.activity.iter().any(|entry| entry.text.contains(&id)), "{:?}", card.activity);
}

#[test]
fn status_das_instrucoes_mostra_as_secoes_que_ficaram_de_fora() {
    let world = world();
    let root = world.dir.join("projeto-instrucoes");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("CLAUDE.md"), format!("# Regras\ncurtas\n## Enorme\n{}\n", "x".repeat(60_000))).unwrap();
    let project = world
        .db()
        .insert_project(&NewProject {
            name: "instrucoes",
            symbol: "folder",
            description: "",
            path: &root.to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .unwrap()
        .id;
    let argo = world.agent("argo", "Argo", project);
    let status = world.command(&argo, "project_instructions_status", json!({ "projectId": project }));
    assert!(!status.is_error, "{}", status.text);
    let files: Value = serde_json::from_str(&status.text).unwrap();
    assert_eq!(files[0]["file"], "CLAUDE.md");
    assert_eq!(files[0]["truncated"], true);
    assert_eq!(files[0]["omittedSections"], json!(["Enorme"]));
}

#[test]
fn comandos_de_projeto_listam_arquivos_ranqueados_sem_pastas_ignoradas_e_validam_o_escopo_do_historico() {
    let world = world();
    let root = world.dir.join("projeto-arquivos");
    for file in ["README.md", "src/main.rs", "src/util/main_helper.rs", "node_modules/pacote/main.js"] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }
    let project = world
        .db()
        .insert_project(&NewProject {
            name: "arquivos",
            symbol: "folder",
            description: "",
            path: root.to_str().unwrap(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .unwrap()
        .id;
    let argo = world.agent("argo", "Argo", project);
    let paths = |outcome: Outcome| -> Vec<String> {
        assert!(!outcome.is_error, "{}", outcome.text);
        serde_json::from_str::<Vec<Value>>(&outcome.text)
            .unwrap()
            .iter()
            .map(|entry| entry["path"].as_str().unwrap().to_string())
            .collect()
    };

    let all = paths(world.command(&argo, "list_project_files", json!({ "projectId": project })));
    assert_eq!(all, ["README.md", "src/main.rs", "src/util/main_helper.rs"]);

    let by_name = paths(world.command(&argo, "list_project_files", json!({ "projectId": project, "query": "MAIN" })));
    assert_eq!(by_name, ["src/main.rs", "src/util/main_helper.rs"]);

    let locale = crate::i18n::locale_from_app(world.app.handle());
    let history = world.command(&argo, "load_history_page", json!({ "projectId": project, "scopeKind": "channel" }));
    assert!(history.is_error);
    assert!(history.text.contains(crate::i18n::text(locale, "commandsExt.projects.channelIdRequired")), "{}", history.text);
}

#[test]
fn escopo_de_chat_direto_deixou_de_existir_no_historico() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let locale = crate::i18n::locale_from_app(world.app.handle());

    let history = world.command(&argo, "load_history_page", json!({ "projectId": project, "scopeKind": "agent", "agent": "argo" }));

    assert!(history.is_error);
    let expected = crate::i18n::format(locale, "commandsExt.projects.unknownScope", &[("scope", "agent")]);
    assert!(history.text.contains(&expected), "{}", history.text);
}

#[test]
fn web_search_pelo_commands_call_rejeita_consulta_vazia_com_erro_localizado() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let locale = crate::i18n::locale_from_app(world.app.handle());

    let empty = world.command(&argo, "web_search", json!({ "query": "   " }));
    assert!(empty.is_error);
    assert!(empty.text.contains(crate::i18n::text(locale, "orchestrator.webSearch.emptyQuery")), "{}", empty.text);
}

#[test]
fn configure_connector_pelo_commands_call_valida_nome_e_id_com_erros_localizados() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let locale = crate::i18n::locale_from_app(world.app.handle());

    // Sem Bypass, configure_connector exige confirmação explícita do usuário.
    let pending = world.command(&argo, "configure_connector", json!({ "name": "Docs", "command": "npx" }));
    assert!(!pending.is_error, "{}", pending.text);
    assert!(pending.text.contains("awaiting_user_confirmation"), "{}", pending.text);

    world
        .app
        .state::<crate::state::AppState>()
        .permissions
        .set_mode(
            world.app.handle(),
            crate::permissions::ExecutionOrigin::project(project),
            crate::permissions::ExecutionMode::Bypass,
        )
        .expect("bypass");

    let nameless = world.command(&argo, "configure_connector", json!({ "name": "  " }));
    assert!(nameless.is_error);
    assert!(nameless.text.contains(crate::i18n::text(locale, "commandsExt.mcpConnections.nameRequired")), "{}", nameless.text);

    let bad_id = world.command(&argo, "configure_connector", json!({ "name": "Docs", "id": "###" }));
    assert!(bad_id.is_error);
    assert!(bad_id.text.contains(crate::i18n::text(locale, "commandsExt.mcpConnections.invalidId")), "{}", bad_id.text);
}

#[test]
fn comandos_de_artefato_resolvem_caminho_relativo_e_agrupam_pelo_commands_call() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    let created = world.command(
        &argo,
        "create_artifact",
        json!({ "projectId": project, "kind": "documento", "title": "Guia", "filePath": "docs/guia.md" }),
    );
    assert!(!created.is_error, "{}", created.text);
    let created: Value = serde_json::from_str(&created.text).unwrap();
    let file_path = created["filePath"].as_str().expect("filePath");
    assert!(file_path.starts_with("C:/projetos/a") && file_path.ends_with("guia.md"), "{file_path}");
    let id = created["id"].as_str().unwrap().to_string();

    let group = world.command(&argo, "create_artifact_group", json!({ "projectId": project, "name": "Guias" }));
    assert!(!group.is_error, "{}", group.text);
    let group: Value = serde_json::from_str(&group.text).unwrap();
    let assigned = world.command(
        &argo,
        "assign_artifacts_group",
        json!({ "projectId": project, "artifactIds": [id], "groupId": group["id"] }),
    );
    assert!(!assigned.is_error, "{}", assigned.text);
    assert_eq!(assigned.text.trim(), "1");

    let listed = world.command(&argo, "list_artifact_groups", json!({ "projectId": project }));
    assert!(listed.text.contains("Guias"), "{}", listed.text);

    let cleared = world.command(
        &argo,
        "update_artifact",
        json!({ "projectId": project, "id": id, "filePath": "  " }),
    );
    assert!(!cleared.is_error, "{}", cleared.text);
    let cleared: Value = serde_json::from_str(&cleared.text).unwrap();
    assert!(cleared["filePath"].is_null() || cleared["filePath"] == "", "{cleared}");

    let removed = world.command(&argo, "delete_artifact", json!({ "projectId": project, "id": id }));
    assert!(!removed.is_error, "{}", removed.text);
}

#[test]
fn comandos_de_equipe_enfileiram_e_pausam_pelo_commands_call_com_erros_localizados() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let locale = crate::i18n::locale_from_app(world.app.handle());

    let ember = world.command(&argo, "enqueue_queued_request", json!({ "projectId": project, "to": "ember", "text": "oi" }));
    assert!(ember.is_error);
    assert!(ember.text.contains(crate::i18n::text(locale, "commands.team.emberNoQueue")), "{}", ember.text);

    let queued = world.command(&argo, "enqueue_queued_request", json!({ "projectId": project, "to": "argo", "text": "depois" }));
    assert!(!queued.is_error, "{}", queued.text);
    let record: Value = serde_json::from_str(&queued.text).unwrap();
    let listed = world.command(&argo, "list_queued_requests", json!({}));
    assert!(listed.text.contains("depois"), "{}", listed.text);

    let paused = world.command(&argo, "set_agent_paused", json!({ "projectId": project, "agent": "argo", "paused": true }));
    assert!(!paused.is_error, "{}", paused.text);
    let pauses = world.command(&argo, "list_agent_pauses", json!({}));
    assert!(pauses.text.contains("argo"), "{}", pauses.text);
    assert!(record["id"].is_number(), "{record}");
}

#[test]
fn backlog_delete_item_apaga_so_o_card_com_plano_e_preserva_etapas_e_texto() {
    let world = world();
    let project = world.project("delete-so-card");
    world
        .app
        .state::<crate::state::AppState>()
        .permissions
        .set_mode(world.app.handle(), crate::permissions::ExecutionOrigin::project(project), crate::permissions::ExecutionMode::Bypass)
        .expect("modo bypass");
    let argo = world.agent("argo", "Argo", project);
    let card_id = world.create(&argo, "Card com plano");
    let plan: crate::db::ItemPlanInput =
        serde_json::from_value(json!({
            "state": "vinculado",
            "proposal": "Resumo\n#lote 1|Base|Meta|Tarefa",
            "plan": { "id": card_id, "name": "Plano", "meta": "proposta aceita" }
        }))
        .unwrap();
    world.db().save_item_plan(project, &card_id, &plan).unwrap();

    let outcome = world.call(&argo, "backlog_delete_item", json!({ "item_id": card_id }));
    assert!(!outcome.is_error, "{}", outcome.text);

    let snapshot = world.db().list_backlog(project).unwrap();
    assert!(snapshot.items.iter().all(|item| item.id != card_id));
    let stage = snapshot.items.iter().find(|item| item.title == "Base").expect("etapa mantida");
    assert_eq!(stage.parent, None);
    assert!(snapshot.items.iter().any(|item| item.parent.as_deref() == Some(stage.id.as_str())));
    let documents = world.db().list_artifacts(project).unwrap();
    assert!(documents.is_empty(), "o artefato de plano sai junto com o card");
    let kept = world.command(&argo, "list_artifacts", json!({ "projectId": project }));
    assert!(kept.text.contains("documento-1"), "{}", kept.text);

    let next = world.create(&argo, "Card seguinte");
    assert_ne!(next, card_id, "as etapas soltas seguram o id antigo");
}
