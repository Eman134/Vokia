use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::db::{
    work_steps_session_key, BacklogItem, MicroTask, NewArtifactDocument, NewProject,
    Db, NewTurnWorkSteps, ScriptBlock,
};

use super::args::MemoryGraphSaveArgs;
use super::compact_context::build_compact_memory_context_for_query;
use super::context_graph::build_context_graph;
use super::graph_model::{QueryIntent, REL_ARTIFACT_LINK, REL_CONFLICT_RISK, REL_TASK_PATH};
use super::graph_prepopulate::{prepopulate_card_graph_from_plan, prepopulate_triage_graph_from_work_steps};
use super::graph_query::query_memory_graph;
use super::graph_save::save_memory_graph_fact;

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

struct TempDbDir(PathBuf);

impl TempDbDir {
    fn new() -> Self {
        Self(crate::test_dirs::temp_dir().join(format!(
            "vokia-context-graph-test-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::SeqCst)
        )))
    }

    fn open(&self) -> Db {
        Db::open(&self.0).expect("temp db should open")
    }
}

impl Drop for TempDbDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn create_test_project(db: &Db, name: &str) -> i64 {
    db.insert_project(&NewProject {
        name,
        symbol: "folder",
        description: "",
        path: &format!("C:/tmp/{name}"),
        origin_kind: "folder",
        origin_repo: None,
    })
    .expect("project should be created")
    .id
}

fn make_active_card(id: &str, title: &str, who: &str, column: &str, files: Vec<&str>) -> BacklogItem {
    BacklogItem {
        id: id.to_string(),
        public_id: None,
        title: title.to_string(),
        kind: "task".to_string(),
        state: "vinculado".to_string(),
        stage: None,
        triage_step: None,
        parent: None,
        feature: None,
        tags: Vec::new(),
        description: None,
        plan: None,
        plan_note: None,
        user_request: None,
        children: None,
        who: who.to_string(),
        by: "voce".to_string(),
        is_new: None,
        column: Some(column.to_string()),
        priority: None,
        estimate: None,
        effort: None,
        execution_style: None,
        workspace_mode: None,
        questions: Vec::new(),
        micro: if files.is_empty() {
            Vec::new()
        } else {
            vec![MicroTask {
                id: format!("{id}-m1"),
                title: "Executar etapa".to_string(),
                who: who.to_string(),
                model: "sonnet".to_string(),
                status: "em andamento".to_string(),
                script: ScriptBlock {
                    context: "ctx".to_string(),
                    files: files.into_iter().map(str::to_string).collect(),
                    steps: vec!["step".to_string()],
                    done: vec!["done".to_string()],
                    limits: Vec::new(),
                },
                returned: None,
                learned: None,
            }]
        },
        criteria: Vec::new(),
        activity: Vec::new(),
        links: Vec::new(),
        origin: "usuario".to_string(),
        branch: None,
        worktree_path: None,
        closed_by: None,
        closed_at: None,
        auto_attempts: 0,
        sprint_id: None,
        last_activity_at: None,
        interaction_count: 0,
        review_gate: false,
        error: None,
    }
}

#[test]
fn empty_project_returns_empty_graph_gracefully() {
    let dir = TempDbDir::new();
    let db = dir.open();
    let project_id = create_test_project(&db, "empty-graph");

    let graph = build_context_graph(&db, project_id).expect("graph should build");
    assert_eq!(graph.project_id, project_id);
    assert!(graph.nodes.iter().all(|n| n.id == "keyword:vokia-tools" || n.id.starts_with("vokia-tool:")));
    for definition in crate::mcp::tools::definitions(crate::i18n::Locale::PtBr) {
        let id = format!("vokia-tool:{}", definition["name"].as_str().expect("nome da ferramenta"));
        assert!(graph.nodes.iter().any(|n| n.id == id), "{id} fora do grafo");
    }
    assert!(!graph.edges.is_empty());
    assert!(graph.optimizations.is_empty());
}

#[test]
fn detects_conflict_when_two_cards_touch_same_file() {
    let dir = TempDbDir::new();
    let db = dir.open();
    let project_id = create_test_project(&db, "conflict-graph");

    let card_a = make_active_card("PIX-3", "Webhook Pix", "nina", "In progress", vec![]);
    let card_b = make_active_card("PAY-12", "Confirmar Pix", "leo", "In review", vec![]);
    db.save_backlog_item(project_id, &card_a).unwrap();
    db.save_backlog_item(project_id, &card_b).unwrap();

    let key_a = work_steps_session_key(project_id, "nina", Some("PIX-3"));
    db.insert_turn_work_steps(&NewTurnWorkSteps {
        project_id,
        agent: "nina",
        session_key: &key_a,
        card_id: Some("PIX-3"),
        provider: Some("claude"),
        block: "[work steps]\nfiles (ok): edit src/api/pix.ts\n[end work steps]",
        step_count: 1,
        omitted_count: 0,
        created_at: 1_000,
    })
    .unwrap();

    let key_b = work_steps_session_key(project_id, "leo", Some("PAY-12"));
    db.insert_turn_work_steps(&NewTurnWorkSteps {
        project_id,
        agent: "leo",
        session_key: &key_b,
        card_id: Some("PAY-12"),
        provider: Some("claude"),
        block: "[work steps]\nfiles (ok): edit src/api/pix.ts, create src/api/confirmacao.ts\n[end work steps]",
        step_count: 1,
        omitted_count: 0,
        created_at: 2_000,
    })
    .unwrap();

    let graph = build_context_graph(&db, project_id).expect("graph should build");

    let pix_node = graph
        .nodes
        .iter()
        .find(|n| n.kind == "file" && n.path.as_deref() == Some("src/api/pix.ts"))
        .expect("pix.ts node should exist");
    assert!(pix_node.conflict_risk);
    assert_eq!(pix_node.agents, vec!["leo", "nina"]);
    assert_eq!(pix_node.card_ids, vec!["PAY-12", "PIX-3"]);

    let conf_node = graph
        .nodes
        .iter()
        .find(|n| n.kind == "file" && n.path.as_deref() == Some("src/api/confirmacao.ts"))
        .expect("confirmacao.ts node should exist");
    assert!(!conf_node.conflict_risk);

    assert!(graph
        .edges
        .iter()
        .any(|e| e.kind == REL_CONFLICT_RISK && e.target == pix_node.id));
    assert!(graph
        .optimizations
        .iter()
        .any(|o| o.kind == "conflict" && o.files.contains(&"src/api/pix.ts".to_string())));
    assert!(graph.optimizations.iter().any(|o| o.kind == "order"));
}

#[test]
fn builds_nodes_edges_and_artifact_links_for_active_cards() {
    let dir = TempDbDir::new();
    let db = dir.open();
    let project_id = create_test_project(&db, "full-graph");

    let active = make_active_card(
        "WEB-21",
        "Parcelas no checkout",
        "davi",
        "In progress",
        vec!["src/CheckoutPix.tsx", "src/parcelas.ts"],
    );
    let done_card = make_active_card(
        "WEB-10",
        "Antigo",
        "nina",
        "Done",
        vec!["src/legacy.ts"],
    );
    db.save_backlog_item(project_id, &active).unwrap();
    db.save_backlog_item(project_id, &done_card).unwrap();

    db.create_artifact_document(
        project_id,
        NewArtifactDocument {
            kind: "especificacao".to_string(),
            title: "Spec CheckoutPix.tsx".to_string(),
            summary: Some("Detalha o fluxo de parcelas".to_string()),
            body: None,
            file_path: None,
            tags: vec!["checkout".to_string()],
            author: Some("iara".to_string()),
            ..Default::default()
        },
    )
    .unwrap();

    let graph = build_context_graph(&db, project_id).expect("graph should build");

    assert!(graph.nodes.iter().any(|n| n.kind == "card" && n.label == "WEB-21"));
    assert!(!graph.nodes.iter().any(|n| n.kind == "card" && n.label == "WEB-10"));
    assert!(graph.nodes.iter().any(|n| n.kind == "artifact" && n.label == "Spec CheckoutPix.tsx"));
    assert!(graph.edges.iter().any(|e| e.kind == REL_TASK_PATH));
    assert!(graph.edges.iter().any(|e| e.kind == REL_ARTIFACT_LINK));
    assert!(graph.optimizations.iter().any(|o| o.kind == "context"));
    assert!(graph.optimizations.iter().any(|o| o.kind == "artifact"));
}

#[test]
fn e2e_full_card_triage_plan_and_memory_graph_flow() {
    let dir = TempDbDir::new();
    let db = dir.open();
    let project_id = create_test_project(&db, "e2e-flow");

    // 1. Card criado em triagem com plano multi-etapa (2 micro-etapas)
    let mut card = make_active_card(
        "E2E-1",
        "Implementar autenticação com refresh token",
        "flint",
        "Backlog",
        vec!["src/auth/token.rs", "src/auth/middleware.ts"],
    );
    let mut step2 = card.micro[0].clone();
    step2.id = "E2E-1-m2".to_string();
    step2.title = "Integrar middleware e testes".to_string();
    step2.status = "ready".to_string();
    card.micro.push(step2);
    db.save_backlog_item(project_id, &card).unwrap();

    // 2. Agente salva decisão arquitetural conectada a palavras-chave e card
    let saved = save_memory_graph_fact(
        &db,
        MemoryGraphSaveArgs {
            project_id,
            fact: "Usar rotação de refresh token com revogação em SQLite".to_string(),
            category: Some("decisao".to_string()),
            files: vec!["src/auth/token.rs".to_string()],
            card_id: Some("E2E-1".to_string()),
            author: Some("flint".to_string()),
            wing: None,
            room: None,
            supersede_id: None,
            keywords: vec!["autenticacao".to_string(), "refresh".to_string()],
            relations: Vec::new(),
        },
    )
    .expect("memory_graph_save should succeed");
    assert_eq!(saved.source, "decisao");

    // 3. Aceita o plano e inicia desenvolvimento (In progress + atualização de etapa)
    card.column = Some("In progress".to_string());
    card.micro[0].status = "feito".to_string();
    card.micro[1].status = "em andamento".to_string();
    db.save_backlog_item(project_id, &card).unwrap();
    db.move_backlog_item(project_id, &card.id, "In progress").unwrap();

    // 4. Outro agente consulta o grafo via palavra-chave (2-hop)
    let query_res = query_memory_graph(&db, project_id, "autenticacao", 10, QueryIntent::General)
        .expect("memory_graph_query should succeed");
    assert!(query_res.nodes.iter().any(|n| n.kind == "decision"));
    assert!(query_res.nodes.iter().any(|n| n.kind == "keyword" && n.label == "autenticacao"));
    assert!(query_res.compact_context.contains("[decisões]"));

    // 5. Contexto compacto injetado nas delegações contém decisões, palavras-chave e instruções
    let compact = build_compact_memory_context_for_query(&db, project_id, Some("E2E-1"), Some("flint"), None, 2200);
    assert!(compact.contains("[núcleo]"));
    assert!(compact.contains("[palavras-chave]"));
    assert!(compact.contains("memory_graph_query"));
    assert!(compact.contains("find_symbol"));
    assert!(compact.contains("search_workspace_files"));
}

#[test]
fn triage_work_steps_and_plan_prepopulate_card_graph_and_prioritize_context() {
    let dir = TempDbDir::new();
    let db = dir.open();
    let project_id = create_test_project(&db, "triage-graph");

    let mut card = make_active_card(
        "TRI-1",
        "Corrigir fila de notificacoes",
        "argo",
        "Backlog",
        vec!["src/notify/queue.rs"],
    );
    card.priority = Some("alta".to_string());
    db.save_backlog_item(project_id, &card).unwrap();

    prepopulate_triage_graph_from_work_steps(
        &db,
        project_id,
        "TRI-1",
        "argo",
        "[work steps]\nfiles (ok): read src/notify/worker.rs\n[end work steps]",
    );
    prepopulate_card_graph_from_plan(
        &db,
        project_id,
        "TRI-1",
        "argo",
        &crate::db::ItemPlanInput {
            state: "proposto".to_string(),
            proposal: Some("Priorizar retry exponencial na fila".to_string()),
            plan: None,
            agent: Some("argo".to_string()),
            public_id: Some("TRI-1".to_string()),
        },
    );

    let edges = db.list_memory_edges(project_id).unwrap();
    assert!(edges
        .iter()
        .any(|e| e.source_node == "card:TRI-1" && e.target_node == "file:src/notify/worker.rs"));

    let compact = build_compact_memory_context_for_query(&db, project_id, Some("TRI-1"), Some("flint"), None, 2200);
    assert!(compact.contains("[prioridade da task] TRI-1 (alta)"));
    assert!(compact.contains("[contexto triagem]"));
}

#[test]
fn normalize_graph_path_strips_worktree_root_prefixes_and_temp_files() {
    use super::file_touches::normalize_graph_path_for_project;

    let root = r"C:\Users\Kayke\Documents\Projetos\Vokia";
    assert_eq!(
        normalize_graph_path_for_project(
            r"create C:\Users\Kayke\AppData\Roaming\com.vokia.desktop\temp\worktrees\1\T18\desktop\src\App.vue",
            Some(root)
        ),
        Some("desktop/src/App.vue".to_string())
    );
    assert_eq!(
        normalize_graph_path_for_project(
            r"C:\Users\Kayke\Documents\Projetos\Vokia\desktop\src-tauri\src\main.rs",
            Some(root)
        ),
        Some("desktop/src-tauri/src/main.rs".to_string())
    );
    assert_eq!(
        normalize_graph_path_for_project(
            r"C:/Users/Kayke/Documents/Projetos/Vokia/.vokia/temp/item-165-antes-depois.html",
            Some(root)
        ),
        None
    );
}

#[test]
fn compact_context_for_query_prioritizes_relevant_memories_over_static_pinned_and_honors_locale() {
    use super::compact_context::build_compact_memory_context_for_query;
    use crate::db::{MemoryCategory, MemoryOriginType, NewProjectMemory};

    let dir = TempDbDir::new();
    let db = dir.open();
    let project_id = create_test_project(&db, "compact-query");
    db.save_setting("app_language", "en-US").unwrap();

    for i in 0..6 {
        db.insert_project_memory(&NewProjectMemory {
            id: &format!("pin-{i}"),
            project_id,
            fact: &format!("Macro architecture overview section {i} describing generic layout."),
            source: "macro",
            origin_type: MemoryOriginType::Auto,
            pinned: true,
            author: Some("ember"),
            category: Some(MemoryCategory::Architecture),
            now_ms: 100 + i,
        })
        .unwrap();
    }
    db.insert_project_memory(&NewProjectMemory {
        id: "pitfall-migrations",
        project_id,
        fact: "SQLite migrations must be idempotent and never rely on creation-only schemas.",
        source: "review",
        origin_type: MemoryOriginType::Review,
        pinned: false,
        author: None,
        category: Some(MemoryCategory::Pitfall),
        now_ms: 200,
    })
    .unwrap();

    let compact = build_compact_memory_context_for_query(
        &db,
        project_id,
        None,
        Some("flint"),
        Some("SQLite migrations idempotent"),
        1800,
    );
    assert!(compact.contains("[project memory & graph — layers]"), "{compact}");
    assert!(compact.contains("SQLite migrations must be idempotent"), "{compact}");
    assert!(!compact.contains("Vokia Tools"), "{compact}");
}

#[test]
fn query_memory_graph_omits_vokia_tools_on_domain_queries_and_cleans_edges_on_forget() {
    let dir = TempDbDir::new();
    let db = dir.open();
    let project_id = create_test_project(&db, "graph-tools-filter");

    let saved = save_memory_graph_fact(
        &db,
        MemoryGraphSaveArgs {
            project_id,
            fact: "Checkout payments use idempotency keys persisted in SQLite.".to_string(),
            category: Some("decisao".to_string()),
            files: vec![],
            card_id: None,
            author: Some("argo".to_string()),
            wing: None,
            room: None,
            supersede_id: None,
            keywords: vec!["checkout".to_string(), "idempotency".to_string()],
            relations: vec![],
        },
    )
    .unwrap();

    let domain_res = query_memory_graph(&db, project_id, "checkout idempotency", 10, QueryIntent::default()).unwrap();
    assert!(!domain_res.nodes.iter().any(|n| n.id.starts_with("vokia-tool:")));
    assert!(!domain_res.compact_context.contains("Vokia Tools"));

    let tools_res = query_memory_graph(&db, project_id, "vokia tools", 10, QueryIntent::default()).unwrap();
    assert!(tools_res.nodes.iter().any(|n| n.id.starts_with("vokia-tool:")));

    assert!(!db.list_memory_edges(project_id).unwrap().is_empty());
    db.forget_project_memory(project_id, &saved.id).unwrap();
    assert!(
        db.list_memory_edges(project_id)
            .unwrap()
            .into_iter()
            .all(|e| e.source_node != format!("memory:{}", saved.id) && e.target_node != format!("memory:{}", saved.id))
    );
}
