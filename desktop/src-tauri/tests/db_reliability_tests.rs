use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::{Db, DbState};
use crate::db::{HistoryScope, NewProject, ORIGIN_FOLDER};

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vokia-db-rel-{prefix}-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn wal_mode_and_concurrent_reader_work_while_writer_holds_transaction() {
    let dir = temp_dir("wal");
    let db = Db::open(&dir).expect("abrir banco");

    let mode: String = db
        .conn()
        .unwrap()
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode.to_lowercase(), "wal");

    let project = db
        .insert_project(&NewProject {
            name: "WalProj",
            symbol: "W",
            description: "",
            path: "/tmp/wal",
            origin_kind: ORIGIN_FOLDER,
            origin_repo: None,
        })
        .unwrap();

    // Segura o writer em transação aberta e confirma que reader lê sem deadlock/bloqueio.
    let mut writer = db.conn().unwrap();
    let tx = writer.transaction().unwrap();
    let count: i64 = db
        .read_conn()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM projects WHERE id = ?1",
            [project.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    tx.commit().unwrap();
}

#[test]
fn versioned_migrations_record_latest_version_and_recover_runs_on_reopen() {
    let dir = temp_dir("migrations");
    let project_id = {
        let db = Db::open(&dir).expect("abrir banco 1");
        let version: i64 = db
            .conn()
            .unwrap()
            .query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 22);

        let project = db
            .insert_project(&NewProject {
                name: "MigProj",
                symbol: "M",
                description: "",
                path: "/tmp/mig",
                origin_kind: ORIGIN_FOLDER,
                origin_repo: None,
            })
            .unwrap();
        db.conn()
            .unwrap()
            .execute(
                "INSERT INTO orch_runs(project_id, agent, request, state, started_at) VALUES (?1, 'axiom', 'teste', 'em_andamento', 100)",
                [project.id],
            )
            .unwrap();
        project.id
    };

    // Reabrir o banco já na versão 21: migrações não reexecutam, mas recovery de startup marca como interrompido.
    let state = DbState::open(&dir);
    let db = state.require().expect("reabrir banco 2");
    let run_state: String = db
        .conn()
        .unwrap()
        .query_row(
            "SELECT state FROM orch_runs WHERE project_id = ?1",
            [project_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(run_state, "interrompido");
}

#[test]
fn load_history_page_paginates_thread_even_after_hundreds_of_other_messages() {
    let dir = temp_dir("pagination");
    let db = Db::open(&dir).expect("abrir banco");
    let project = db
        .insert_project(&NewProject {
            name: "PageProj",
            symbol: "P",
            description: "",
            path: "/tmp/page",
            origin_kind: ORIGIN_FOLDER,
            origin_repo: None,
        })
        .unwrap();

    // 5 mensagens antigas na thread item-old
    {
        let conn = db.conn().unwrap();
        for i in 1..=5_i64 {
            conn.execute(
                "INSERT INTO messages(project_id, from_agent, to_agent, text, created_at, item_id) VALUES (?1, 'user', 'axiom', ?2, ?3, 'item-old')",
                rusqlite::params![project.id, format!("thread msg {i}"), 1000 + i],
            )
            .unwrap();
        }
        // 520 mensagens posteriores fora da thread (ultrapassando HISTORY_LIMIT=500)
        for i in 1..=520_i64 {
            conn.execute(
                "INSERT INTO messages(project_id, from_agent, to_agent, text, created_at) VALUES (?1, 'user', 'axiom', ?2, ?3)",
                rusqlite::params![project.id, format!("noise {i}"), 2000 + i],
            )
            .unwrap();
        }
    }

    // Página 1 da thread (últimas 3)
    let page1 = db
        .load_history_page(project.id, &HistoryScope::Thread("item-old".into()), None, 3)
        .unwrap();
    assert_eq!(page1.events.len(), 3);
    assert!(page1.has_more);
    assert!(page1.next_before_id.is_some());

    // Página 2 usando o cursor before_id (as 2 mais antigas)
    let page2 = db
        .load_history_page(
            project.id,
            &HistoryScope::Thread("item-old".into()),
            page1.next_before_id,
            3,
        )
        .unwrap();
    assert_eq!(page2.events.len(), 2);
    assert!(!page2.has_more);
    assert!(page2.next_before_id.is_none());
    assert!(page2.events.last().unwrap().id < page1.events.first().unwrap().id);
}

#[test]
fn orch_events_append_and_query_and_shutdown_marks_runs_interrupted() {
    let dir = temp_dir("orch-events");
    let db = Db::open(&dir).expect("abrir banco");
    let project = db
        .insert_project(&NewProject {
            name: "EvtProj",
            symbol: "E",
            description: "",
            path: "/tmp/evt",
            origin_kind: ORIGIN_FOLDER,
            origin_repo: None,
        })
        .unwrap();

    let id1 = db
        .append_orch_event(
            project.id,
            Some("item-41"),
            Some("axiom"),
            "decision_answered",
            &serde_json::json!({ "answer": "Aprovar" }),
            1000,
        )
        .unwrap();
    let id2 = db
        .append_orch_event(
            project.id,
            Some("item-41"),
            Some("axiom"),
            "checkpoint_created",
            &serde_json::json!({ "turn": 1 }),
            2000,
        )
        .unwrap();
    assert!(id2 > id1);

    let events = db
        .list_orch_events(project.id, Some("item-41"), None, 10)
        .unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].kind, "checkpoint_created");
    assert_eq!(events[1].kind, "decision_answered");

    db.conn()
        .unwrap()
        .execute(
            "INSERT INTO orch_runs(project_id, agent, request, state, started_at) VALUES (?1, 'axiom', 'run ativa', 'em_andamento', 100)",
            [project.id],
        )
        .unwrap();
    let marked = db.mark_running_interrupted(5000).unwrap();
    assert_eq!(marked, 1);
    db.checkpoint_wal();
}
