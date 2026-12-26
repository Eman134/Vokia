use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::{Db, DbState};
use crate::db::{HistoryScope, MemoryEvidence, NewProject, ORIGIN_FOLDER};

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let dir = crate::test_dirs::temp_dir().join(format!(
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
        assert_eq!(version, 58);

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
                "INSERT INTO orch_runs(project_id, agent, request, state, started_at) VALUES (?1, 'argo', 'teste', 'em_andamento', 100)",
                [project.id],
            )
            .unwrap();
        project.id
    };

    // Reabrir o banco já atualizado: migrações não reexecutam, mas recovery de startup marca como interrompido.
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
                "INSERT INTO messages(project_id, from_agent, to_agent, text, created_at, item_id) VALUES (?1, 'user', 'argo', ?2, ?3, 'item-old')",
                rusqlite::params![project.id, format!("thread msg {i}"), 1000 + i],
            )
            .unwrap();
        }
        // 520 mensagens posteriores fora da thread (ultrapassando HISTORY_LIMIT=500)
        for i in 1..=520_i64 {
            conn.execute(
                "INSERT INTO messages(project_id, from_agent, to_agent, text, created_at) VALUES (?1, 'user', 'argo', ?2, ?3)",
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
            Some("argo"),
            "decision_answered",
            &serde_json::json!({ "answer": "Aprovar" }),
            1000,
        )
        .unwrap();
    let id2 = db
        .append_orch_event(
            project.id,
            Some("item-41"),
            Some("argo"),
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
            "INSERT INTO orch_runs(project_id, agent, request, state, started_at) VALUES (?1, 'argo', 'run ativa', 'em_andamento', 100)",
            [project.id],
        )
        .unwrap();
    let marked = db.mark_running_interrupted(5000).unwrap();
    assert_eq!(marked, 1);
    db.checkpoint_wal();
}

#[test]
fn pty_workspace_persists_sessions_state_and_erases_cleanly() {
    use crate::db::{PersistedPtySession, PersistedPtyWorkspaceState, LAYOUT_COLUMNS};

    let dir = temp_dir("pty-db");
    {
        let db = Db::open(&dir).expect("abrir banco");
        db.save_pty_workspace_state(&PersistedPtyWorkspaceState {
            workspace_open: true,
            dock_mode: true,
            layout_mode: LAYOUT_COLUMNS.to_string(),
            focused_id: Some("pty-b".to_string()),
            zoomed_id: Some("pty-a".to_string()),
        })
        .unwrap();

        db.upsert_pty_session(&PersistedPtySession {
            id: "pty-a".to_string(),
            position: 0,
            provider_id: "claude".to_string(),
            model: "opus".to_string(),
            effort: Some("high".to_string()),
            cwd: "C:/Vokia".to_string(),
            title: "claude --model opus".to_string(),
            live_title: None,
            cli_session_id: Some("11111111-1111-4111-8111-111111111111".to_string()),
            cols: 120,
            rows: 32,
            created_at: 100,
            updated_at: 100,
        })
        .unwrap();

        db.upsert_pty_session(&PersistedPtySession {
            id: "pty-b".to_string(),
            position: 1,
            provider_id: "codex".to_string(),
            model: "gpt-6-luna".to_string(),
            effort: None,
            cwd: "C:/Vokia".to_string(),
            title: "codex -m gpt-6-luna".to_string(),
            live_title: Some("Refatoração".to_string()),
            cli_session_id: None,
            cols: 100,
            rows: 30,
            created_at: 200,
            updated_at: 200,
        })
        .unwrap();

        db.update_pty_cli_session_id("pty-b", Some("01a25bc0-12cf-70c1-9c83-7695bec7c01d"), 250)
            .unwrap();
        db.update_pty_live_title("pty-a", Some("Resumo Claude"), 260)
            .unwrap();
    }

    let db2 = Db::open(&dir).expect("reabrir banco");
    let loaded = db2.load_pty_workspace().unwrap();
    assert_eq!(loaded.sessions.len(), 2);
    assert_eq!(loaded.sessions[0].id, "pty-a");
    assert_eq!(loaded.sessions[0].live_title.as_deref(), Some("Resumo Claude"));
    assert_eq!(loaded.sessions[1].id, "pty-b");
    assert_eq!(
        loaded.sessions[1].cli_session_id.as_deref(),
        Some("01a25bc0-12cf-70c1-9c83-7695bec7c01d")
    );
    assert!(loaded.state.workspace_open);
    assert!(loaded.state.dock_mode);
    assert_eq!(loaded.state.focused_id.as_deref(), Some("pty-b"));
    assert_eq!(loaded.state.zoomed_id.as_deref(), Some("pty-a"));

    db2.delete_pty_session("pty-a").unwrap();
    let after_del = db2.load_pty_workspace().unwrap();
    assert_eq!(after_del.sessions.len(), 1);
    assert_eq!(after_del.state.zoomed_id, None);
    assert_eq!(after_del.state.focused_id.as_deref(), Some("pty-b"));

    db2.erase_all().unwrap();
    let after_erase = db2.load_pty_workspace().unwrap();
    assert!(after_erase.sessions.is_empty());
    assert!(!after_erase.state.workspace_open);
}

#[test]
fn migrated_database_without_memory_evidence_records_file_evidence_after_reopen() {
    let dir = temp_dir("evidence");
    let project_id = {
        let db = Db::open(&dir).expect("abrir banco 1");
        let project = db
            .insert_project(&NewProject {
                name: "EvidenceProj",
                symbol: "E",
                description: "",
                path: "/tmp/evidence",
                origin_kind: ORIGIN_FOLDER,
                origin_repo: None,
            })
            .unwrap();
        db.conn()
            .unwrap()
            .execute_batch("DROP TABLE memory_evidence; DELETE FROM schema_version WHERE version >= 44;")
            .unwrap();
        project.id
    };

    let db = Db::open(&dir).expect("reabrir banco");
    let evidence = MemoryEvidence {
        memory_id: "memoria".to_string(),
        path: "src/lib.rs".to_string(),
        content_hash: "hash".to_string(),
    };
    db.record_memory_evidence(project_id, &evidence, 1)
        .expect("gravar evidência");

    let stored = db.list_memory_evidence(project_id).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].path, evidence.path);
}

#[test]
fn migracao_apaga_os_chats_diretos_e_mantem_canal_card_e_conversa_entre_agentes() {
    let dir = temp_dir("direct-chats");
    let project_id = {
        let db = Db::open(&dir).expect("abrir banco 1");
        let project = db
            .insert_project(&NewProject {
                name: "Diretos",
                symbol: "D",
                description: "",
                path: "/tmp/diretos",
                origin_kind: ORIGIN_FOLDER,
                origin_repo: None,
            })
            .unwrap();
        let conn = db.conn().unwrap();
        for (from, to, text, channel, item) in [
            ("user", "ember", "direto ida", None, None),
            ("ember", "user", "direto volta", None, None),
            ("ember", "user", "no geral", Some(0_i32), None::<&str>),
            ("user", "ember", "no card", None, Some("item-1")),
            ("ember", "argo", "entre agentes", None, None),
        ] {
            conn.execute(
                "INSERT INTO messages(project_id, from_agent, to_agent, text, created_at, channel_id, item_id) \
                 VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6)",
                rusqlite::params![project.id, from, to, text, channel.map(i64::from), item],
            )
            .unwrap();
        }
        conn.execute("DELETE FROM schema_version WHERE version >= 48", []).unwrap();
        project.id
    };

    let db = Db::open(&dir).expect("reabrir banco");

    let conn = db.conn().unwrap();
    let mut statement = conn.prepare("SELECT text FROM messages WHERE project_id = ?1 ORDER BY id").unwrap();
    let kept: Vec<String> = statement
        .query_map([project_id], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(kept, vec!["no geral", "no card", "entre agentes"]);
}

#[test]
fn migracao_cria_o_registro_de_permissoes_em_banco_que_nasceu_sem_ele() {
    let dir = temp_dir("permission-results");
    let project_id = {
        let db = Db::open(&dir).expect("abrir banco 1");
        let project = db
            .insert_project(&NewProject {
                name: "Permissoes",
                symbol: "P",
                description: "",
                path: "/tmp/permissoes",
                origin_kind: ORIGIN_FOLDER,
                origin_repo: None,
            })
            .unwrap();
        db.conn()
            .unwrap()
            .execute_batch("DROP TABLE permission_results; DELETE FROM schema_version WHERE version >= 48;")
            .unwrap();
        project.id
    };

    let db = Db::open(&dir).expect("reabrir banco");

    assert!(db.permission_results(project_id, 10).expect("ler permissões").is_empty());
}

#[test]
fn migracao_solta_a_instrucao_antiga_do_ember_e_preserva_a_editada() {
    const OLD: &str = "Você é o orquestrador geral. Apenas delegue tarefas entre os outros agentes do time e não execute nada diretamente (não edite arquivos, não rode comandos nem faça implementações por conta própria). Ao delegar para o líder do time, preserve integralmente o escopo do pedido na mensagem da delegação (por exemplo, se o usuário pediu ação de vários ou de todos os agentes, instrua explicitamente o líder a delegar em paralelo para eles e retornar o resultado consolidado).";
    const EDITED: &str = "Fale do time como a pessoa escreveu.";
    let dir = temp_dir("flow-wording");
    let projects = {
        let db = Db::open(&dir).expect("abrir banco 1");
        let ids = ["Padrao", "Editado"].map(|name| {
            db.insert_project(&NewProject {
                name,
                symbol: "F",
                description: "",
                path: &format!("/tmp/{name}"),
                origin_kind: ORIGIN_FOLDER,
                origin_repo: None,
            })
            .unwrap()
            .id
        });
        let conn = db.conn().unwrap();
        for (project, text) in ids.iter().zip([OLD, EDITED]) {
            conn.execute(
                "INSERT INTO project_agents(project_id, id, name, role, avatar, cli, model, command, builtin, title, extra_instructions) \
                 VALUES (?1, 'ember', 'Ember', 'Orquestrador', 'ember', '', '', '', 1, 'Orquestrador do time', ?2)",
                rusqlite::params![project, text],
            )
            .unwrap();
        }
        conn.execute("DELETE FROM schema_version WHERE version >= 54", []).unwrap();
        ids
    };

    let db = Db::open(&dir).expect("reabrir banco");

    let [untouched, edited] = projects.map(|project| db.read_project_agent(project, "ember").unwrap().expect("ember"));
    assert_eq!(untouched.extra_instructions, "");
    assert_eq!(edited.extra_instructions, EDITED);
    assert_eq!(untouched.title.as_deref(), Some("Orquestrador dos agentes"));
}

#[test]
fn migracao_v55_aceita_links_e_preserva_os_artefatos_e_a_busca() {
    let dir = temp_dir("v55-links");
    let project = {
        let db = Db::open(&dir).expect("abrir banco");
        let project = db
            .insert_project(&NewProject {
                name: "Links",
                symbol: "L",
                description: "",
                path: "/tmp/links",
                origin_kind: ORIGIN_FOLDER,
                origin_repo: None,
            })
            .unwrap()
            .id;
        let document = |title: &str| crate::db::NewArtifactDocument {
            kind: "documento".to_string(),
            title: title.to_string(),
            body: Some("conteudoantigo".to_string()),
            ..Default::default()
        };
        db.create_artifact_document(project, document("Antes da migração")).unwrap();
        let conn = db.conn().unwrap();
        let old_schema: String = conn
            .query_row("SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'artifact_documents'", [], |row| row.get(0))
            .unwrap();
        let old_schema = old_schema.replace(",'link'", "");
        conn.execute_batch(&format!(
            "DROP TRIGGER search_artifacts_ai;
             DROP TRIGGER search_artifacts_au;
             ALTER TABLE artifact_documents DROP COLUMN source_url;
             ALTER TABLE artifact_documents DROP COLUMN extraction_error;
             CREATE TEMP TABLE saved AS SELECT * FROM artifact_documents;
             DROP TABLE artifact_documents;
             {};
             INSERT INTO artifact_documents SELECT * FROM saved;
             DROP TABLE saved;
             DELETE FROM schema_version WHERE version >= 55;",
            old_schema.replace(", source_url TEXT", "").replace(", extraction_error TEXT", "")
        ))
        .unwrap();
        project
    };

    let db = Db::open(&dir).expect("reabrir banco");

    let kept = db.list_artifact_summaries(project).unwrap();
    assert_eq!(kept.iter().map(|summary| summary.title.as_str()).collect::<Vec<_>>(), ["Antes da migração"]);
    let link = db
        .create_artifact_document(
            project,
            crate::db::NewArtifactDocument {
                kind: "link".to_string(),
                title: "Depois".to_string(),
                source_url: Some("https://example.com/".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(link.source_url.as_deref(), Some("https://example.com/"));
    let found: i64 = db
        .conn()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM search_artifacts_fts WHERE search_artifacts_fts MATCH 'conteudoantigo'", [], |row| row.get(0))
        .unwrap();
    assert_eq!(found, 1);
}

const RELEASED_SCHEMA: &str = include_str!("fixtures/schema-v0.40.5.sql");

fn schema_objects(db: &Db) -> std::collections::BTreeSet<String> {
    let conn = db.conn().unwrap();
    let names = |kind: &str| -> Vec<String> {
        let mut statement = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = ?1 AND name NOT LIKE 'sqlite_%'")
            .unwrap();
        let rows = statement.query_map([kind], |row| row.get(0)).unwrap();
        rows.collect::<Result<_, _>>().unwrap()
    };
    let mut objects: std::collections::BTreeSet<String> =
        ["index", "trigger"].iter().flat_map(|kind| names(kind).into_iter().map(move |name| format!("{kind} {name}"))).collect();
    for table in names("table") {
        let mut columns = conn.prepare("SELECT name, type, \"notnull\", dflt_value, pk FROM pragma_table_info(?1)").unwrap();
        let rows = columns
            .query_map([&table], |row| {
                Ok(format!(
                    "{table}.{} {} notnull={} default={:?} pk={}",
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .unwrap();
        objects.extend(rows.map(Result::unwrap));
    }
    objects
}

// Mudar um schema antigo só alcança bancos novos: quem já migrou fica sem a tabela, a coluna ou o índice.
#[test]
fn banco_migrado_da_versao_publicada_fica_igual_a_um_novo() {
    let released = temp_dir("released");
    rusqlite::Connection::open(released.join(super::DB_FILE)).unwrap().execute_batch(RELEASED_SCHEMA).unwrap();

    let migrated = schema_objects(&Db::open(&released).expect("migrar o banco publicado"));
    let fresh = schema_objects(&Db::open(&temp_dir("fresh")).expect("banco novo"));

    let missing: Vec<_> = fresh.difference(&migrated).collect();
    let extra: Vec<_> = migrated.difference(&fresh).collect();
    assert!(missing.is_empty() && extra.is_empty(), "faltam no migrado: {missing:#?}\nsobram no migrado: {extra:#?}");
}
