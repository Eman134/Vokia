use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::db::{ClearConversationScope, Db, NewDecision, NewProject};

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        TempDir(std::env::temp_dir().join(format!(
            "vokia-decisions-test-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::SeqCst)
        )))
    }

    fn open(&self) -> Db {
        Db::open(&self.0).expect("o banco de teste deveria abrir")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn project(db: &Db) -> i64 {
    db.insert_project(&NewProject {
        name: "video",
        symbol: "folder",
        description: "",
        path: "C:/projetos/video",
        origin_kind: "folder",
        origin_repo: None,
    })
    .expect("o projeto deveria ser criado")
    .id
}

fn decide(db: &Db, project_id: i64, item_id: &str, title: &str, created_at: i64) -> i64 {
    let options = vec!["Aprovar".to_string(), "Ajustar".to_string()];
    db.insert_decision(&NewDecision {
        project_id,
        item_id: Some(item_id),
        agent: "argo",
        kind: "revisao",
        title,
        detail: "Roteiro com 3 cenas",
        options: &options,
        questions: &[],
        request: "#checkpoint:plano-1.1",
        channel_id: None,
        created_at,
    })
    .expect("a decisão deveria ser gravada")
}

#[test]
fn decisao_aberta_sobrevive_a_reabrir_o_banco_e_respondida_nao_volta() {
    let dir = TempDir::new();
    let (answered, open) = {
        let db = dir.open();
        let project_id = project(&db);
        let answered = decide(&db, project_id, "1", "Revisar roteiro", 10);
        let open = decide(&db, project_id, "1", "Revisar edição", 20);
        db.resolve_decision(answered, Some("Aprovar"), 30).unwrap();
        (answered, open)
    };

    let db = dir.open();
    let pending = db.open_decisions().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].id, open);
    assert_eq!(pending[0].options, vec!["Aprovar", "Ajustar"]);
    assert_eq!(pending[0].request, "#checkpoint:plano-1.1");

    let history = db.item_decisions_since(pending[0].project_id, &["1".to_string()], 0).unwrap();
    let resolved = history.iter().find(|decision| decision.id == answered).unwrap();
    assert_eq!(resolved.answer.as_deref(), Some("Aprovar"));
    assert_eq!(resolved.resolved_at, Some(30));
}

#[test]
fn responder_de_novo_nao_troca_a_resposta_gravada() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    let id = decide(&db, project_id, "1", "Revisar roteiro", 10);

    db.resolve_decision(id, Some("Aprovar"), 20).unwrap();
    db.resolve_decision(id, Some("Ajustar: mais curto"), 30).unwrap();

    let stored = db.item_decisions_since(project_id, &["1".to_string()], 0).unwrap();
    assert_eq!(stored[0].answer.as_deref(), Some("Aprovar"));
}

#[test]
fn parar_o_card_fecha_so_as_decisoes_dele_e_o_historico_respeita_o_inicio_da_execucao() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    decide(&db, project_id, "1", "Antes da execução", 5);
    decide(&db, project_id, "1", "Na execução", 15);
    let other = decide(&db, project_id, "2", "Outro card", 15);

    db.dismiss_item_decisions(project_id, "1", 40).unwrap();

    let pending: Vec<i64> = db.open_decisions().unwrap().into_iter().map(|decision| decision.id).collect();
    assert_eq!(pending, vec![other]);
    let since = db.item_decisions_since(project_id, &["1".to_string()], 10).unwrap();
    assert_eq!(since.len(), 1);
    assert_eq!(since[0].title, "Na execução");
    assert!(since[0].answer.is_none(), "decisão dispensada fica sem resposta");
}

#[test]
fn rodada_de_perguntas_aberta_volta_com_multi_e_recomendada_ao_reabrir() {
    let dir = TempDir::new();
    let questions = vec![
        crate::events::DecisionQuestion {
            title: "Qual plataforma?".to_string(),
            options: vec!["Discord".to_string(), "Telegram".to_string()],
            multi: false,
            recommended: Some("Discord".to_string()),
        },
        crate::events::DecisionQuestion {
            title: "Quais módulos?".to_string(),
            options: vec!["Combate".to_string(), "Loja".to_string()],
            multi: true,
            recommended: None,
        },
    ];
    {
        let db = dir.open();
        let project_id = project(&db);
        db.insert_decision(&NewDecision {
            project_id,
            item_id: None,
            agent: "ember",
            kind: "pergunta",
            title: "Escopo",
            detail: "",
            options: &[],
            questions: &questions,
            request: "",
            channel_id: None,
            created_at: 10,
        })
        .expect("a rodada deveria ser gravada");
    }

    let pending = dir.open().open_decisions().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].questions, questions);
}

fn decide_at(db: &Db, project_id: i64, agent: &str, kind: &str, item_id: Option<&str>, channel_id: Option<i64>) -> i64 {
    db.insert_decision(&NewDecision {
        project_id,
        item_id,
        agent,
        kind,
        title: "Pergunta",
        detail: "",
        options: &[],
        questions: &[],
        request: "",
        channel_id,
        created_at: 10,
    })
    .expect("a decisão deveria ser gravada")
}

fn answered_ids(db: &Db, project_id: i64) -> Vec<i64> {
    db.answered_decisions(Some(project_id), 100).unwrap().iter().map(|decision| decision.id).collect()
}

fn scope(kind: &str) -> ClearConversationScope {
    ClearConversationScope { kind: Some(kind.to_string()), ..Default::default() }
}

#[test]
fn historico_traz_so_o_respondido_de_qualquer_tipo_e_do_projeto_pedido() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    let other_project = db
        .insert_project(&NewProject {
            name: "outro",
            symbol: "folder",
            description: "",
            path: "C:/projetos/outro",
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("o outro projeto deveria ser criado")
        .id;
    let choice = decide_at(&db, project_id, "argo", "escolha", None, Some(0));
    let plan = decide_at(&db, project_id, "argo", "plano", Some("1"), None);
    let open = decide_at(&db, project_id, "argo", "pergunta", None, None);
    let dismissed = decide_at(&db, project_id, "argo", "pergunta", None, None);
    let elsewhere = decide_at(&db, other_project, "argo", "escolha", None, None);
    db.resolve_decision(choice, Some("A"), 20).unwrap();
    db.resolve_decision(plan, Some("Aprovar"), 21).unwrap();
    db.resolve_decision(dismissed, None, 22).unwrap();
    db.resolve_decision(elsewhere, Some("B"), 23).unwrap();

    assert_eq!(answered_ids(&db, project_id), vec![choice, plan]);
    assert!(!answered_ids(&db, project_id).contains(&open));
    assert_eq!(db.answered_decisions(None, 100).unwrap().len(), 3, "sem projeto traz de todos");
    assert_eq!(db.answered_decisions(Some(project_id), 1).unwrap()[0].id, plan, "o limite fica com os mais recentes");
}

#[test]
fn limpar_a_conversa_apaga_so_o_respondido_que_a_tela_mostrava() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    let in_thread = decide_at(&db, project_id, "argo", "revisao", Some("1"), None);
    let plan_item = decide_at(&db, project_id, "argo", "revisao", Some("plano-1.2"), None);
    let other_thread = decide_at(&db, project_id, "argo", "revisao", Some("10"), None);
    let other_plan_item = decide_at(&db, project_id, "argo", "revisao", Some("plano-10.1"), None);
    let general = decide_at(&db, project_id, "argo", "escolha", None, Some(0));
    let channel = decide_at(&db, project_id, "argo", "escolha", None, Some(7));
    let direct = decide_at(&db, project_id, "argo", "escolha", None, None);
    let still_open = decide_at(&db, project_id, "argo", "escolha", Some("1"), None);
    for id in [in_thread, plan_item, other_thread, other_plan_item, general, channel, direct] {
        db.resolve_decision(id, Some("ok"), 20).unwrap();
    }

    let thread = ClearConversationScope { item_id: Some("1".to_string()), ..scope("thread") };
    db.clear_messages_scoped(project_id, Some(&thread)).unwrap();
    assert_eq!(answered_ids(&db, project_id), vec![other_thread, other_plan_item, general, channel, direct]);

    db.clear_messages_scoped(project_id, Some(&scope("general"))).unwrap();
    let channel_scope = ClearConversationScope { channel_id: Some(7), ..scope("channel") };
    db.clear_messages_scoped(project_id, Some(&channel_scope)).unwrap();
    assert_eq!(answered_ids(&db, project_id), vec![other_thread, other_plan_item, direct]);

    let agent = ClearConversationScope { agent: Some("argo".to_string()), ..scope("agent") };
    db.clear_messages_scoped(project_id, Some(&agent)).unwrap();
    assert_eq!(answered_ids(&db, project_id), vec![other_thread, other_plan_item]);

    db.clear_messages_scoped(project_id, None).unwrap();
    assert!(answered_ids(&db, project_id).is_empty());
    assert_eq!(db.open_decisions().unwrap().iter().map(|d| d.id).collect::<Vec<_>>(), vec![still_open]);
}
