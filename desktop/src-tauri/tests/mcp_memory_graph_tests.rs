use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};

use super::backlog_tests::{world, Caller, Outcome, World};
use crate::db::NewProject;

static NEXT_REPO: AtomicU32 = AtomicU32::new(0);

const STALE_CHANGED: &str = "src/auth/token.rs: alterado";
const STALE_MISSING: &str = "src/auth/token.rs: ausente";
const STALE_WARNING: &str = "⚠ evidência mudou";
const RECENT_MEMORIES: usize = 30;
const OLDEST_UPDATE_MS: i64 = 1;

struct Repo {
    root: PathBuf,
}

impl Repo {
    fn new() -> Repo {
        let root = crate::test_dirs::temp_dir().join(format!(
            "vokia-memory-graph-{}-{}",
            std::process::id(),
            NEXT_REPO.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(root.join("src/auth")).expect("pasta do repositório de teste");
        Repo { root }
    }

    fn write(&self, rel: &str, body: &str) {
        let path = self.root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn project_on_disk(world: &World, repo: &Repo) -> i64 {
    world
        .db()
        .save_setting("app_language", "pt-BR")
        .expect("idioma do teste");
    world
        .db()
        .insert_project(&NewProject {
            name: "grafo",
            symbol: "folder",
            description: "",
            path: &repo.path().to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto no disco")
        .id
}

fn save(world: &World, who: &Caller, args: Value) -> Outcome {
    world.call(who, "memory_graph_save", args)
}

fn saved_id(outcome: &Outcome) -> String {
    assert!(!outcome.is_error, "{}", outcome.text);
    let memory: Value = serde_json::from_str(&outcome.text).expect("memória em JSON");
    memory["id"].as_str().expect("id da memória").to_string()
}

fn compact_context(world: &World, who: &Caller, args: Value) -> String {
    let outcome = world.call(who, "memory_graph_query", args);
    assert!(!outcome.is_error, "{}", outcome.text);
    let body: Value = serde_json::from_str(&outcome.text).expect("resposta em JSON");
    body["compactContext"].as_str().unwrap_or_default().to_string()
}

fn dispatcher_query(world: &World, who: &Caller, arguments: Value) -> Value {
    let outcome = world.call(
        who,
        "app_command_call",
        json!({ "name": "memory_graph_query", "arguments": arguments }),
    );
    assert!(!outcome.is_error, "{}", outcome.text);
    serde_json::from_str(&outcome.text).expect("resultado do dispatcher em JSON")
}

fn evidence_status(result: &Value, memory_id: &str) -> Option<String> {
    result["evidence"]
        .as_array()?
        .iter()
        .find(|report| report["memoryId"] == memory_id)
        .and_then(|report| report["status"].as_str())
        .map(str::to_string)
}

#[test]
fn fato_com_arquivo_alterado_ou_apagado_volta_marcado_como_evidencia_obsoleta() {
    let world = world();
    let repo = Repo::new();
    repo.write("src/auth/token.rs", "pub fn rotate() {}\n");
    let project = project_on_disk(&world, &repo);
    let argo = world.agent("argo", "Argo", project);

    let id = saved_id(&save(
        &world,
        &argo,
        json!({
            "fact": "Rotação de refresh token fica em token.rs com revogação em SQLite",
            "category": "decisao",
            "files": ["src/auth/token.rs"],
        }),
    ));
    let query = json!({ "query": "refresh token" });

    let fresh = compact_context(&world, &argo, query.clone());
    assert!(fresh.contains("Rotação de refresh token"), "{fresh}");
    assert!(!fresh.contains(STALE_WARNING), "{fresh}");
    let result = dispatcher_query(&world, &argo, json!({ "projectId": project, "query": "refresh token" }));
    assert_eq!(evidence_status(&result, &id).as_deref(), Some("current"));

    repo.write("src/auth/token.rs", "pub fn rotate_v2() {}\n");
    let changed = compact_context(&world, &argo, query.clone());
    assert!(changed.contains(STALE_WARNING) && changed.contains(STALE_CHANGED), "{changed}");
    let result = dispatcher_query(&world, &argo, json!({ "projectId": project, "query": "refresh token" }));
    assert_eq!(evidence_status(&result, &id).as_deref(), Some("changed"));

    std::fs::remove_file(repo.path().join("src/auth/token.rs")).unwrap();
    let missing = compact_context(&world, &argo, query);
    assert!(missing.contains(STALE_MISSING), "{missing}");
}

#[test]
fn reafirmar_o_fato_com_o_codigo_atual_renova_a_evidencia() {
    let world = world();
    let repo = Repo::new();
    repo.write("src/auth/token.rs", "v1\n");
    let project = project_on_disk(&world, &repo);
    let argo = world.agent("argo", "Argo", project);
    let fact = json!({
        "fact": "Rotação de refresh token fica em token.rs com revogação em SQLite",
        "files": ["src/auth/token.rs"],
    });
    let id = saved_id(&save(&world, &argo, fact.clone()));

    repo.write("src/auth/token.rs", "v2\n");
    let reinforced = saved_id(&save(&world, &argo, fact));

    assert_eq!(reinforced, id, "a deduplicação deveria reforçar a mesma memória");
    let result = dispatcher_query(&world, &argo, json!({ "projectId": project, "query": "refresh token" }));
    assert_eq!(evidence_status(&result, &id).as_deref(), Some("current"));
}

#[test]
fn consulta_parafraseada_e_sem_acento_ranqueia_o_fato_relevante_acima_do_casamento_fraco() {
    let world = world();
    let repo = Repo::new();
    let project = project_on_disk(&world, &repo);
    let argo = world.agent("argo", "Argo", project);
    let relevant = saved_id(&save(
        &world,
        &argo,
        json!({ "fact": "Fila de notificações usa retry exponencial com teto de cinco tentativas", "category": "padrao" }),
    ));
    saved_id(&save(
        &world,
        &argo,
        json!({ "fact": "Painel de configurações mostra a fila de builds do CI em tempo real", "category": "macro" }),
    ));

    let result = dispatcher_query(
        &world,
        &argo,
        json!({ "projectId": project, "query": "tentativas exponencial notificacoes fila" }),
    );

    let first = result["memories"][0]["id"].as_str().unwrap_or_default();
    assert_eq!(first, relevant, "{}", result["memories"]);
}

#[test]
fn memoria_antiga_relevante_vira_no_mesmo_com_mais_de_24_memorias_recentes() {
    let world = world();
    let repo = Repo::new();
    let project = project_on_disk(&world, &repo);
    let argo = world.agent("argo", "Argo", project);
    let old = saved_id(&save(
        &world,
        &argo,
        json!({ "fact": "Criptografia de backups usa chave derivada com argon2id", "category": "padrao" }),
    ));
    world.db().touch_project_memory(project, &old, OLDEST_UPDATE_MS).unwrap();
    for index in 0..RECENT_MEMORIES {
        saved_id(&save(
            &world,
            &argo,
            json!({ "fact": format!("Convenção de layout tela{index:03} usa grade própria"), "category": "padrao" }),
        ));
    }

    let result = dispatcher_query(&world, &argo, json!({ "projectId": project, "query": "argon2id backups" }));

    let node_id = format!("memory:{old}");
    let nodes = result["nodes"].as_array().expect("nós");
    assert!(nodes.iter().any(|node| node["id"] == node_id.as_str()), "{}", result["nodes"]);
}

#[test]
fn relacao_tipada_valida_vira_aresta_e_intent_filtra_o_que_e_seguido() {
    let world = world();
    let repo = Repo::new();
    let project = project_on_disk(&world, &repo);
    let argo = world.agent("argo", "Argo", project);
    let base = saved_id(&save(
        &world,
        &argo,
        json!({ "fact": "Camada de sincronização offline guarda operações pendentes em fila local", "category": "padrao" }),
    ));
    let dependent = saved_id(&save(
        &world,
        &argo,
        json!({
            "fact": "Resolução de conflitos do editor colaborativo reaplica operações pendentes",
            "category": "padrao",
            "keywords": ["sincronizacao"],
            "relations": [{ "to": format!("memory:{base}"), "predicate": "depends_on" }],
        }),
    ));

    let edges = world.db().list_memory_edges(project).unwrap();
    let edge = edges
        .iter()
        .find(|e| e.source_node == format!("memory:{dependent}") && e.relation == "depends_on")
        .expect("aresta depends_on gravada");
    assert_eq!(edge.target_node, format!("memory:{base}"));
    assert!((edge.confidence - 0.7).abs() < f64::EPSILON, "{}", edge.confidence);

    let result = dispatcher_query(
        &world,
        &argo,
        json!({ "projectId": project, "query": "conflitos editor colaborativo", "intent": "dependencies" }),
    );
    let kinds: Vec<&str> = result["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|edge| edge["kind"].as_str())
        .collect();
    assert!(!kinds.is_empty(), "{}", result["edges"]);
    assert!(kinds.iter().all(|kind| matches!(*kind, "depends_on" | "part_of")), "{kinds:?}");
    let base_node = format!("memory:{base}");
    assert!(
        result["nodes"].as_array().unwrap().iter().any(|n| n["id"] == base_node.as_str()),
        "a dependência deveria entrar pelo salto tipado: {}",
        result["nodes"]
    );

    let via_mcp = compact_context(
        &world,
        &argo,
        json!({ "query": "conflitos editor colaborativo", "intent": "dependencies" }),
    );
    assert!(via_mcp.contains("Resolução de conflitos"), "{via_mcp}");
}

#[test]
fn relacao_invalida_e_recusada_com_detalhe_e_nada_e_gravado() {
    let world = world();
    let repo = Repo::new();
    let project = project_on_disk(&world, &repo);
    let argo = world.agent("argo", "Argo", project);
    let fact = "Exportação de relatórios roda em worker separado do processo principal";

    let bad_predicate = save(
        &world,
        &argo,
        json!({ "fact": fact, "relations": [{ "to": "card:item-1", "predicate": "blocks" }] }),
    );
    assert!(bad_predicate.is_error);
    assert!(
        bad_predicate.text.contains("blocks") && bad_predicate.text.contains("depends_on"),
        "{}",
        bad_predicate.text
    );

    let bad_target = save(
        &world,
        &argo,
        json!({ "fact": fact, "relations": [{ "to": "item-1", "predicate": "part_of" }] }),
    );
    assert!(bad_target.is_error);
    assert!(bad_target.text.contains("'item-1'"), "{}", bad_target.text);

    let unknown_memory = save(
        &world,
        &argo,
        json!({ "fact": fact, "relations": [{ "to": "memory:mem-inexistente", "predicate": "contradicts" }] }),
    );
    assert!(unknown_memory.is_error);
    assert!(unknown_memory.text.contains("mem-inexistente"), "{}", unknown_memory.text);

    assert!(world.db().list_project_memories(project).unwrap().is_empty());
    let intent = world.call(&argo, "memory_graph_query", json!({ "query": "x", "intent": "porque" }));
    assert!(intent.is_error);
    assert!(intent.text.contains("porque") && intent.text.contains("dependencies"), "{}", intent.text);
}

#[test]
fn chamada_legada_sem_intent_nem_relations_continua_funcionando() {
    let world = world();
    let repo = Repo::new();
    let project = project_on_disk(&world, &repo);
    let argo = world.agent("argo", "Argo", project);

    saved_id(&save(
        &world,
        &argo,
        json!({ "fact": "Uploads grandes vão em partes de oito megabytes", "category": "macro", "keywords": ["upload"], "card_id": "item-9" }),
    ));
    let context = compact_context(&world, &argo, json!({ "query": "upload", "limit": 5 }));

    assert!(context.contains("[memórias]") && context.contains("oito megabytes"), "{context}");
}

#[test]
fn fato_fixado_grava_arestas_com_confianca_maior_que_o_afirmado_comum() {
    let world = world();
    let repo = Repo::new();
    let project = project_on_disk(&world, &repo);
    let argo = world.agent("argo", "Argo", project);
    let pinned = saved_id(&save(
        &world,
        &argo,
        json!({ "fact": "Arquitetura hexagonal separa domínio de adaptadores", "category": "macro", "card_id": "item-2" }),
    ));

    let edges = world.db().list_memory_edges(project).unwrap();
    let about = edges
        .iter()
        .find(|e| e.source_node == format!("memory:{pinned}") && e.relation == "about_card")
        .expect("aresta about_card");
    assert!((about.confidence - 0.85).abs() < f64::EPSILON, "{}", about.confidence);
}

#[test]
fn dispatcher_salva_relacao_tipada_em_camel_case() {
    let world = world();
    let repo = Repo::new();
    repo.write("src/sync.rs", "pub fn flush() {}\n");
    let project = project_on_disk(&world, &repo);
    let argo = world.agent("argo", "Argo", project);

    let outcome = world.call(
        &argo,
        "app_command_call",
        json!({
            "name": "memory_graph_save",
            "arguments": {
                "projectId": project,
                "fact": "Flush da sincronização acontece só ao fechar o documento",
                "cardId": "item-4",
                "files": ["src/sync.rs"],
                "relations": [{ "to": "file:src/sync.rs", "predicate": "part_of" }],
            },
        }),
    );
    let id = saved_id(&outcome);

    let edges = world.db().list_memory_edges(project).unwrap();
    let source = format!("memory:{id}");
    assert!(edges.iter().any(|e| e.source_node == source && e.relation == "part_of" && e.target_node == "file:src/sync.rs"));
    assert!(edges.iter().any(|e| e.source_node == source && e.relation == "about_card" && e.target_node == "card:item-4"));
    let result = dispatcher_query(&world, &argo, json!({ "projectId": project, "query": "flush sincronização" }));
    assert_eq!(evidence_status(&result, &id).as_deref(), Some("current"));
}

fn dispatcher_call(world: &World, who: &Caller, name: &str, arguments: Value) -> Value {
    let outcome = world.call(who, "app_command_call", json!({ "name": name, "arguments": arguments }));
    assert!(!outcome.is_error, "{}", outcome.text);
    serde_json::from_str(&outcome.text).expect("resultado do dispatcher em JSON")
}

#[test]
fn dispatcher_salva_memoria_com_categoria_explicita_ou_inferida_e_lista_com_categoria() {
    let world = world();
    let repo = Repo::new();
    let project = project_on_disk(&world, &repo);
    let argo = world.agent("argo", "Argo", project);

    let explicit = dispatcher_call(
        &world,
        &argo,
        "save_project_memory",
        json!({ "projectId": project, "fact": "Usamos SQLite local por simplicidade de distribuição", "category": "pitfall" }),
    );
    assert_eq!(explicit["category"], "pitfall");

    let inferred = dispatcher_call(
        &world,
        &argo,
        "save_project_memory",
        json!({ "projectId": project, "fact": "Decidimos manter o grafo compacto por padrão" }),
    );
    assert_eq!(inferred["category"], "decision");

    let listed = dispatcher_call(&world, &argo, "list_project_memories", json!({ "projectId": project }));
    let categories: Vec<&str> = listed.as_array().unwrap().iter().filter_map(|m| m["category"].as_str()).collect();
    assert!(categories.contains(&"pitfall") && categories.contains(&"decision"), "{categories:?}");
}

#[test]
fn sessao_mcp_sem_projeto_vinculado_nao_falha_com_projeto_zero_nem_erro_falso_de_backlog() {
    let world = world();
    let repo = Repo::new();
    let project = project_on_disk(&world, &repo);
    let ember = world.agent("ember", "Ember", 0);

    let artifact_res = world.call(&ember, "artifact", json!({ "op": "list" }));
    assert!(artifact_res.is_error);
    assert!(artifact_res.text.contains("não está vinculada a um projeto"), "{}", artifact_res.text);
    assert!(!artifact_res.text.contains("Não foi possível acessar o backlog"), "{}", artifact_res.text);

    let memory_res = world.call(&ember, "memory_graph_query", json!({ "query": "roles" }));
    assert!(memory_res.is_error);
    assert!(memory_res.text.contains("não está vinculada a um projeto"), "{}", memory_res.text);
    assert!(!memory_res.text.contains("projeto 0 não existe"), "{}", memory_res.text);

    let backlog_res = world.call(&ember, "list_backlog", json!({}));
    assert!(backlog_res.is_error);
    assert!(backlog_res.text.contains("não está vinculada a um projeto"), "{}", backlog_res.text);

    let projects = dispatcher_call(&world, &ember, "list_projects", json!({}));
    assert!(projects.as_array().is_some_and(|list| !list.is_empty()), "{projects}");

    let memories = dispatcher_call(&world, &ember, "list_project_memories", json!({ "projectId": project }));
    assert!(memories.is_array(), "{memories}");
}
