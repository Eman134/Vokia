use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::db::backlog::LinkedPlan;
use crate::db::{Db, DbError, ItemPlanInput, NewArtifactDocument, NewCard, NewProject, OUTCOME_DONE, OUTCOME_FAILED};

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

const PROPOSAL: &str = "Vídeo de lançamento.\n#lote 1|Roteiro|Roteiro aprovado\n#lote 2|Edição|Vídeo editado";
const IN_PROGRESS: &str = "In progress";
const IN_REVIEW: &str = "In review";
const READY: &str = "Ready";
const T0: i64 = 1_000;
const T1: i64 = 2_000;
const T2: i64 = 3_000;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        TempDir(crate::test_dirs::temp_dir().join(format!(
            "vokia-task-executions-test-{}-{}",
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

fn card(db: &Db, project_id: i64, title: &str) -> String {
    db.create_card(
        project_id,
        &NewCard {
            title: title.to_string(),
            description: None,
            origin: "usuario".to_string(),
            links: Vec::new(),
        },
    )
    .expect("o card deveria ser criado")
    .id
}

fn with_plan(db: &Db, project_id: i64, item_id: &str) -> Vec<String> {
    db.save_item_plan(
        project_id,
        item_id,
        &ItemPlanInput {
            state: "vinculado".to_string(),
            proposal: Some(PROPOSAL.to_string()),
            plan: Some(LinkedPlan {
                id: item_id.to_string(),
                name: "Plano".to_string(),
                meta: String::new(),
            }),
            agent: Some("argo".to_string()),
            public_id: None,
        },
    )
    .expect("o plano deveria ser gravado");
    db.plan_stages(project_id, item_id)
        .expect("as etapas deveriam existir")
        .into_iter()
        .map(|stage| stage.id)
        .collect()
}

#[test]
fn card_em_andamento_abre_execucao_e_ao_concluir_ela_fecha_como_concluida() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    let item_id = card(&db, project_id, "Vídeo");

    db.move_backlog_item(project_id, &item_id, IN_PROGRESS).unwrap();
    assert_eq!(db.sync_task_executions(project_id, T0).unwrap(), vec![item_id.clone()]);
    let open = db.current_execution(project_id, &item_id).unwrap().expect("execução aberta");
    assert!(open.ended_at.is_none());

    db.advance_card(project_id, &item_id, IN_REVIEW).unwrap();
    assert!(db.sync_task_executions(project_id, T1).unwrap().is_empty(), "In review mantém a execução aberta");

    db.close_card(project_id, &item_id, "usuario").unwrap();
    db.sync_task_executions(project_id, T2).unwrap();
    let closed = db.executions_of(project_id, &item_id).unwrap();
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].outcome.as_deref(), Some(OUTCOME_DONE));
    assert_eq!(closed[0].ended_at, Some(T2));
}

#[test]
fn card_que_volta_para_ready_fecha_como_parada_e_com_erro_fecha_como_falha() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    let stopped = card(&db, project_id, "Parado");
    let failed = card(&db, project_id, "Falhou");
    for id in [&stopped, &failed] {
        db.move_backlog_item(project_id, id, IN_PROGRESS).unwrap();
    }
    db.sync_task_executions(project_id, T0).unwrap();
    db.mark_execution_error(project_id, &failed, "A CLI caiu").unwrap();
    for id in [&stopped, &failed] {
        db.move_backlog_item(project_id, id, READY).unwrap();
    }
    db.sync_task_executions(project_id, T1).unwrap();

    let outcome = |id: &str| db.executions_of(project_id, id).unwrap()[0].outcome.clone();
    assert_eq!(outcome(&stopped).as_deref(), Some("parada"));
    assert_eq!(outcome(&failed).as_deref(), Some(OUTCOME_FAILED));
}

#[test]
fn etapa_de_plano_em_andamento_nao_abre_execucao_propria() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    let item_id = card(&db, project_id, "Vídeo");
    let stages = with_plan(&db, project_id, &item_id);
    assert_eq!(stages.len(), 2);

    db.start_card(project_id, &item_id).unwrap();
    db.move_backlog_item(project_id, &stages[0], IN_PROGRESS).unwrap();
    db.sync_task_executions(project_id, T0).unwrap();

    assert_eq!(db.executions_of(project_id, &item_id).unwrap().len(), 1);
    assert!(db.executions_of(project_id, &stages[0]).unwrap().is_empty());
}

#[test]
fn rodar_de_novo_abre_execucao_nova_que_comeca_depois_da_anterior() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    let item_id = card(&db, project_id, "Vídeo");

    db.move_backlog_item(project_id, &item_id, IN_PROGRESS).unwrap();
    db.sync_task_executions(project_id, T0).unwrap();
    db.move_backlog_item(project_id, &item_id, READY).unwrap();
    db.sync_task_executions(project_id, T2).unwrap();
    // O ciclo gravado no card é anterior ao fim da execução fechada (relógio do banco x relógio do app).
    db.move_backlog_item(project_id, &item_id, IN_PROGRESS).unwrap();
    db.sync_task_executions(project_id, T2 + 1).unwrap();

    let executions = db.executions_of(project_id, &item_id).unwrap();
    assert_eq!(executions.len(), 2);
    assert!(executions[1].ended_at.is_none());
    assert!(executions[1].started_at >= T2);
    assert_ne!(executions[0].id, executions[1].id);
}

#[test]
fn pausa_sem_execucao_aberta_e_recusada_e_com_execucao_fica_gravada() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    let item_id = card(&db, project_id, "Vídeo");

    assert!(matches!(
        db.set_execution_pause(project_id, &item_id, true),
        Err(DbError::TaskExecutionNotFound(_))
    ));

    db.move_backlog_item(project_id, &item_id, IN_PROGRESS).unwrap();
    db.sync_task_executions(project_id, T0).unwrap();
    db.set_execution_pause(project_id, &item_id, true).unwrap();
    assert!(db.is_execution_paused(project_id, &item_id).unwrap());

    db.move_backlog_item(project_id, &item_id, READY).unwrap();
    db.sync_task_executions(project_id, T1).unwrap();
    assert!(!db.is_execution_paused(project_id, &item_id).unwrap(), "execução fechada não segura mais nada");
}

#[test]
fn ponto_de_revisao_so_vale_para_etapa_de_plano() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    let item_id = card(&db, project_id, "Vídeo");
    let stages = with_plan(&db, project_id, &item_id);

    assert!(matches!(
        db.set_review_gate(project_id, &item_id, true),
        Err(DbError::NotPlanStage(_))
    ));
    assert!(db.set_review_gate(project_id, &stages[0], true).unwrap().review_gate);
    assert!(db.read_card(project_id, &stages[0]).unwrap().review_gate);
    assert!(!db.read_card(project_id, &stages[1]).unwrap().review_gate);
}

#[test]
fn artefato_fica_no_card_e_na_execucao_em_que_nasceu() {
    let dir = TempDir::new();
    let db = dir.open();
    let project_id = project(&db);
    let first = card(&db, project_id, "Vídeo");
    let second = card(&db, project_id, "Outro");
    db.move_backlog_item(project_id, &first, IN_PROGRESS).unwrap();
    db.sync_task_executions(project_id, T0).unwrap();
    let execution = db.current_execution(project_id, &first).unwrap().unwrap();
    let document = db
        .create_artifact_document(
            project_id,
            NewArtifactDocument {
                kind: "arquivo".to_string(),
                title: "Roteiro".to_string(),
                file_path: Some("C:/projetos/video/roteiro.pdf".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    assert!(db.link_artifact_document(project_id, &document.id, &first, Some(execution.id)).unwrap());
    assert!(!db.link_artifact_document(project_id, &document.id, &second, None).unwrap());

    let linked = db.item_artifacts(project_id, &first, Some(execution.id)).unwrap();
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].file_path.as_deref(), Some("C:/projetos/video/roteiro.pdf"));
    assert!(db.item_artifacts(project_id, &second, None).unwrap().is_empty());
}
