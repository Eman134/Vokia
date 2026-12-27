use std::fs;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use super::error::{classify, DbError, DbProblem};
use super::bootstrap::{init_schema, recover_interrupted_runs};
use super::usage_analytics::reprice_flawed_usage;

pub const DB_FILE: &str = "vokia.db";
const BUSY_TIMEOUT: Duration = Duration::from_millis(5000);

pub struct Db {
    writer: Mutex<Connection>,
    reader: Mutex<Connection>,
}

impl Db {
    pub fn open(dir: &Path) -> Result<Db, DbError> {
        fs::create_dir_all(dir).map_err(|error| DbError::Io(dir.to_path_buf(), error))?;
        let path = dir.join(DB_FILE);
        let mut conn = Connection::open(&path).map_err(|error| classify(&path, error))?;
        // SQLite cai para modo somente leitura sem erro na abertura; a falha só apareceria na primeira escrita.
        if conn
            .is_readonly("main")
            .map_err(|error| classify(&path, error))?
        {
            return Err(DbError::ReadOnly(path));
        }
        conn.busy_timeout(BUSY_TIMEOUT)
            .map_err(|error| classify(&path, error))?;
        let _: String = conn
            .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
            .map_err(|error| classify(&path, error))?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(|error| classify(&path, error))?;
        conn.pragma_update(None, "temp_store", "MEMORY")
            .map_err(|error| classify(&path, error))?;
        conn.pragma_update(None, "cache_size", -32_000)
            .map_err(|error| classify(&path, error))?;
        conn.pragma_update(None, "mmap_size", 268_435_456i64)
            .map_err(|error| classify(&path, error))?;
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(|error| classify(&path, error))?;
        init_schema(&mut conn).map_err(|error| classify(&path, error))?;
        recover_interrupted_runs(&conn).map_err(|error| classify(&path, error))?;
        reprice_flawed_usage(&mut conn).map_err(|error| classify(&path, error))?;

        let reader = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|error| classify(&path, error))?;
        reader
            .busy_timeout(BUSY_TIMEOUT)
            .map_err(|error| classify(&path, error))?;
        reader
            .pragma_update(None, "temp_store", "MEMORY")
            .map_err(|error| classify(&path, error))?;
        reader
            .pragma_update(None, "cache_size", -32_000)
            .map_err(|error| classify(&path, error))?;
        reader
            .pragma_update(None, "mmap_size", 268_435_456i64)
            .map_err(|error| classify(&path, error))?;
        reader
            .pragma_update(None, "query_only", true)
            .map_err(|error| classify(&path, error))?;

        Ok(Db {
            writer: Mutex::new(conn),
            reader: Mutex::new(reader),
        })
    }

    pub(crate) fn conn(&self) -> Result<MutexGuard<'_, Connection>, DbError> {
        self.writer.lock().map_err(|_| DbError::Poisoned)
    }

    pub(crate) fn read_conn(&self) -> Result<MutexGuard<'_, Connection>, DbError> {
        self.reader.lock().map_err(|_| DbError::Poisoned)
    }

    pub(crate) fn checkpoint_wal(&self) {
        if let Ok(conn) = self.writer.lock() {
            let _ = conn.execute_batch("PRAGMA optimize; PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }
}

pub struct DbState(Result<Db, DbProblem>);

impl DbState {
    pub fn open(dir: &Path) -> DbState {
        DbState(Db::open(dir).map_err(|error| DbProblem {
            reason: error.to_string(),
        }))
    }

    pub fn problem(&self) -> Option<DbProblem> {
        self.0.as_ref().err().cloned()
    }

    pub fn db(&self) -> Option<&Db> {
        self.0.as_ref().ok()
    }

    pub fn require(&self) -> Result<&Db, DbError> {
        self.0
            .as_ref()
            .map_err(|problem| DbError::Unavailable(problem.reason.clone()))
    }
}

#[cfg(test)]
#[path = "../../tests/db_reliability_tests.rs"]
mod reliability_tests;
