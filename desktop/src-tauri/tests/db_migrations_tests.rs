use std::path::PathBuf;

use rusqlite::Connection;

use super::{backup_path, latest_version, BASE_SCHEMA, BASE_VERSION, HISTORY_RETENTION_DAYS, MIGRATIONS, MS_PER_DAY};
use crate::db::{Db, DbError};

const LIVE_SEGMENTS_VERSION: i64 = 6;

fn fresh_dir(name: &str) -> PathBuf {
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-migr-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn base_database(dir: &std::path::Path) -> Connection {
    let conn = Connection::open(dir.join("vokia.db")).unwrap();
    conn.execute_batch(BASE_SCHEMA).unwrap();
    conn.execute("INSERT INTO schema_version(version) VALUES (?1)", [BASE_VERSION]).unwrap();
    conn
}

fn schema_of(conn: &Connection) -> Vec<String> {
    let mut statement = conn.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY type, name").unwrap();
    let rows = statement.query_map([], |row| row.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

#[test]
fn versoes_das_migracoes_sao_continuas() {
    let versions: Vec<i64> = MIGRATIONS.iter().map(|migration| migration.version).collect();
    let expected: Vec<i64> = (BASE_VERSION + 1..=latest_version()).collect();
    assert_eq!(versions, expected);
}

#[test]
fn banco_antigo_migra_com_os_dados_e_deixa_uma_copia() {
    let dir = fresh_dir("antigo");
    let old = base_database(&dir);
    old.execute("INSERT INTO settings(key, value) VALUES ('theme', 'dark')", []).unwrap();
    old.execute(
        "INSERT INTO usage_records(occurred_at, agent_id, provider_id, model, origin) VALUES (1, 'argo', 'claude', 'm', 'quick')",
        [],
    )
    .unwrap();
    drop(old);

    let db = Db::open(&dir).expect("o banco antigo abre sem ser apagado");
    assert_eq!(db.load_settings().unwrap().get("theme").map(String::as_str), Some("dark"));
    let outcome: String =
        db.conn().unwrap().query_row("SELECT outcome FROM usage_records", [], |row| row.get(0)).unwrap();
    assert_eq!(outcome, "ok");

    let copy = Connection::open(backup_path(&dir.join("vokia.db"), BASE_VERSION)).unwrap();
    let kept: String = copy.query_row("SELECT value FROM settings WHERE key = 'theme'", [], |row| row.get(0)).unwrap();
    assert_eq!(kept, "dark");
    let version: i64 = copy.query_row("SELECT MAX(version) FROM schema_version", [], |row| row.get(0)).unwrap();
    assert_eq!(version, BASE_VERSION);

    let new_dir = fresh_dir("novo");
    let new = Db::open(&new_dir).unwrap();
    assert_eq!(schema_of(&db.conn().unwrap()), schema_of(&new.conn().unwrap()));
}

#[test]
fn banco_sem_o_trecho_em_andamento_ganha_a_tabela_sem_perder_a_conversa() {
    let dir = fresh_dir("trecho");
    let old = base_database(&dir);
    for migration in MIGRATIONS.iter().filter(|migration| migration.version < LIVE_SEGMENTS_VERSION) {
        old.execute_batch(migration.sql).unwrap();
        old.execute("INSERT INTO schema_version(version) VALUES (?1)", [migration.version]).unwrap();
    }
    old.execute("INSERT INTO projects(id, name, symbol, description, path, origin_kind) VALUES (1, 'P', 'P', '', '/p', 'folder')", []).unwrap();
    old.execute(
        "INSERT INTO messages(project_id, from_agent, to_agent, text, created_at, channel_id) VALUES (1, 'user', 'flint', 'oi', 1, 1)",
        [],
    )
    .unwrap();
    old.execute(
        "INSERT INTO orch_runs(project_id, agent, request, state, started_at) VALUES (1, 'flint', 'pedido antigo', 'interrompido', 1)",
        [],
    )
    .unwrap();
    drop(old);

    let db = Db::open(&dir).expect("o banco antigo abre");
    let runs = db.interrupted_runs().unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!((runs[0].request.as_str(), runs[0].channel_id), ("pedido antigo", None));
    let kept: String = db.conn().unwrap().query_row("SELECT text FROM messages", [], |row| row.get(0)).unwrap();
    assert_eq!(kept, "oi");
    assert!(db.live_segments().unwrap().is_empty());
    assert!(backup_path(&dir.join("vokia.db"), LIVE_SEGMENTS_VERSION - 1).exists());
}

#[test]
fn banco_de_versao_mais_nova_e_recusado_sem_ser_tocado() {
    let dir = fresh_dir("futuro");
    let conn = base_database(&dir);
    conn.execute("INSERT INTO schema_version(version) VALUES (?1)", [latest_version() + 1]).unwrap();
    drop(conn);
    assert!(matches!(Db::open(&dir), Err(DbError::UnsupportedSchema { .. })));
}

#[test]
fn historico_antigo_sai_e_consumo_fica() {
    let dir = fresh_dir("retencao");
    let now = chrono::Utc::now().timestamp_millis();
    let old = now - (HISTORY_RETENTION_DAYS + 1) * MS_PER_DAY;
    {
        let db = Db::open(&dir).unwrap();
        let conn = db.conn().unwrap();
        conn.execute("INSERT INTO projects(id, name, symbol, description, path, origin_kind) VALUES (1, 'P', 'P', '', '/p', 'folder')", []).ok();
        conn.execute("PRAGMA foreign_keys = OFF", []).unwrap();
        for created_at in [old, now] {
            conn.execute("INSERT INTO orch_events(project_id, kind, created_at) VALUES (1, 'k', ?1)", [created_at]).unwrap();
            conn.execute(
                "INSERT INTO usage_records(occurred_at, agent_id, provider_id, model, origin) VALUES (?1, 'a', 'p', 'm', 'quick')",
                [created_at],
            )
            .unwrap();
        }
    }
    let db = Db::open(&dir).unwrap();
    let count = |table: &str| -> i64 {
        db.conn().unwrap().query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0)).unwrap()
    };
    assert_eq!(count("orch_events"), 1);
    assert_eq!(count("usage_records"), 2);
}

#[test]
fn panico_com_a_conexao_tomada_nao_inutiliza_o_banco() {
    let dir = fresh_dir("panico");
    let db = std::sync::Arc::new(Db::open(&dir).unwrap());
    let other = std::sync::Arc::clone(&db);
    let crashed = std::thread::spawn(move || {
        let _writer = other.conn().unwrap();
        let _reader = other.read_conn().unwrap();
        panic!("falha com o banco aberto");
    })
    .join();
    assert!(crashed.is_err());
    assert!(db.load_settings().is_ok());
    assert!(db.list_projects().is_ok());
}
