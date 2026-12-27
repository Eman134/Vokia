use super::connection::Db;
use super::error::DbError;

const PINNED_KEY_PREFIX: &str = "pinned_thread:";

fn pinned_key(thread_key: &str) -> String {
    format!("{PINNED_KEY_PREFIX}{thread_key}")
}

fn validate_thread_key(thread_key: &str) -> Result<&str, DbError> {
    let trimmed = thread_key.trim();
    let valid = trimmed
        .strip_prefix("thread:")
        .or_else(|| trimmed.strip_prefix("room:"))
        .is_some_and(|rest| !rest.is_empty());
    if !valid {
        return Err(DbError::InvalidSetting(
            "pinned_thread".to_string(),
            thread_key.to_string(),
        ));
    }
    Ok(trimmed)
}

impl Db {
    pub fn list_pinned_threads(&self) -> Result<Vec<String>, DbError> {
        let conn = self.read_conn()?;
        let like_pattern = format!("{PINNED_KEY_PREFIX}%");
        let mut stmt =
            conn.prepare("SELECT key FROM settings WHERE key LIKE ?1 ORDER BY key ASC")?;
        let keys = stmt
            .query_map([like_pattern], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(keys
            .into_iter()
            .filter_map(|key| key.strip_prefix(PINNED_KEY_PREFIX).map(str::to_string))
            .collect())
    }

    pub fn set_thread_pinned(&self, thread_key: &str, pinned: bool) -> Result<Vec<String>, DbError> {
        let key = validate_thread_key(thread_key)?;
        let conn = self.conn()?;
        if pinned {
            conn.execute(
                "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, '1')",
                [pinned_key(key)],
            )?;
        } else {
            conn.execute("DELETE FROM settings WHERE key = ?1", [pinned_key(key)])?;
        }
        drop(conn);
        self.list_pinned_threads()
    }

    pub fn remove_pinned_thread(&self, thread_key: &str) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "DELETE FROM settings WHERE key = ?1",
            [pinned_key(thread_key)],
        )?;
        Ok(())
    }
}
