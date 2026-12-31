use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::error::{classify, DbError};

// Esquema da versão 1. Fica congelado: toda mudança de esquema entra como arquivo novo em `migrations/`.
const BASE_SCHEMA: &str = include_str!("bootstrap.sql");
const BASE_VERSION: i64 = 1;

struct Migration {
    version: i64,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration { version: 2, sql: include_str!("migrations/0002_backend_qa.sql") },
    Migration { version: 3, sql: include_str!("migrations/0003_ephemeral_room_error.sql") },
    Migration { version: 4, sql: include_str!("migrations/0004_artifact_origin_room.sql") },
    Migration { version: 5, sql: include_str!("migrations/0005_queued_request_worktree.sql") },
    Migration { version: 6, sql: include_str!("migrations/0006_agent_economy_model.sql") },
    Migration { version: 7, sql: include_str!("migrations/0007_live_segments.sql") },
];

const HISTORY_RETENTION_DAYS: i64 = 90;
const MS_PER_DAY: i64 = 24 * 60 * 60 * 1000;

fn latest_version() -> i64 {
    MIGRATIONS.last().map_or(BASE_VERSION, |migration| migration.version)
}

// Banco novo recebe o esquema base e as migrações; banco existente só as que faltam, com uma cópia feita antes.
pub(super) fn init_schema(conn: &mut Connection, path: &Path) -> Result<(), DbError> {
    let current = match recorded_version(conn).map_err(|error| classify(path, error))? {
        Some(version) => version,
        None => {
            create_base(conn).map_err(|error| classify(path, error))?;
            return migrate(conn, BASE_VERSION).map_err(|error| classify(path, error));
        }
    };
    if current > latest_version() || current < BASE_VERSION {
        return Err(DbError::UnsupportedSchema { found: current, supported: latest_version() });
    }
    if current < latest_version() {
        backup(conn, path, current)?;
        migrate(conn, current).map_err(|error| classify(path, error))?;
    }
    Ok(())
}

fn recorded_version(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_version')",
        [],
        |row| row.get(0),
    )?;
    if !exists {
        return Ok(None);
    }
    conn.query_row("SELECT COALESCE(MAX(version), 0) FROM schema_version", [], |row| row.get(0)).map(Some)
}

fn create_base(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(BASE_SCHEMA)?;
    tx.execute("INSERT INTO schema_version(version) VALUES (?1)", [BASE_VERSION])?;
    tx.commit()
}

fn migrate(conn: &mut Connection, from: i64) -> rusqlite::Result<()> {
    for migration in MIGRATIONS.iter().filter(|migration| migration.version > from) {
        let tx = conn.transaction()?;
        tx.execute_batch(migration.sql)?;
        tx.execute("INSERT INTO schema_version(version) VALUES (?1)", [migration.version])?;
        tx.commit()?;
    }
    Ok(())
}

fn backup_path(path: &Path, version: i64) -> PathBuf {
    path.with_extension(format!("v{version}.bak"))
}

// Sem a cópia a migração não começa: é ela que permite voltar atrás se a versão nova der problema.
fn backup(conn: &Connection, path: &Path, version: i64) -> Result<(), DbError> {
    let target = backup_path(path, version);
    let partial = target.with_extension("partial");
    let io_error = |error| DbError::Io(target.clone(), error);
    if partial.exists() {
        fs::remove_file(&partial).map_err(io_error)?;
    }
    conn.execute("VACUUM INTO ?1", [partial.to_string_lossy()]).map_err(|error| classify(path, error))?;
    fs::rename(&partial, &target).map_err(io_error)
}

// Roda a cada abertura do banco.
pub(in crate::db) fn recover_interrupted_runs(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE orch_runs SET state = 'interrompido' WHERE state = 'em_andamento'",
        [],
    )?;
    conn.execute(
        "UPDATE ephemeral_runs SET state = 'interrompido' WHERE state = 'em_andamento'",
        [],
    )?;
    Ok(())
}

// Registros de diagnóstico e resumos de etapas perdem a utilidade com o tempo. Consumo, execuções e conversas ficam.
pub(in crate::db) fn purge_old_history(conn: &Connection, now_ms: i64) -> rusqlite::Result<()> {
    let cutoff = now_ms - HISTORY_RETENTION_DAYS * MS_PER_DAY;
    conn.execute("DELETE FROM orch_events WHERE created_at < ?1", [cutoff])?;
    conn.execute("DELETE FROM turn_work_steps WHERE created_at < ?1", [cutoff])?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/db_migrations_tests.rs"]
mod tests;
