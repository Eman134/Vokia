use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::db::{Db, NewDecision, NewProject};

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
        agent: "axiom",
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
